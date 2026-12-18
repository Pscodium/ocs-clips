//! O gravador: thread de captura, thread de escrita e salvamentos (docs/arquitetura.md).
//!
//! Só a thread de captura toca no nativo. Quem está de fora manda comando por canal e recebe eventos.

use std::{
    io,
    path::PathBuf,
    sync::{
        atomic::{AtomicI32, Ordering},
        mpsc::{channel, sync_channel, Receiver, RecvTimeoutError, Sender, SyncSender, TrySendError},
        Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use capture_sys::{self as capture, AudioConfig, EncoderKind, NativeRecorder, Packet, Source, TickResult};

use crate::{
    h264::{self, ParameterSets},
    mp4::VideoFormat,
    profile::{self, Quality, KEYFRAME_INTERVAL},
    ring::Ring,
    save::{self, SaveError, SavedClip},
    timeline::{AudioSample, Timeline, VideoSample},
};

/// Pacotes em trânsito até a escrita: ~1,5 s de disco parado com as três faixas de áudio. Cheia, descarta
/// até o próximo keyframe.
const WRITER_QUEUE: usize = 512;
/// O último quadro leva até ~60 ms para sair do encoder (ADR 0009), e o áudio, ~20 ms.
const SAVE_DELAY: Duration = Duration::from_millis(120);
/// Guardado além da duração: um keyframe que chega durante o `SAVE_DELAY` não pode descartar o começo
/// do trecho pedido.
const KEEP_MARGIN: Duration = Duration::from_secs(1);
const RETRY_FIRST: Duration = Duration::from_millis(250);
const RETRY_MAX: Duration = Duration::from_secs(5);

#[derive(Clone, Debug)]
pub struct Config {
    pub source: Source,
    pub cursor: bool,
    pub quality: Quality,
    pub fps: u32,
    pub audio: AudioConfig,
    pub duration: Duration,
    /// Nível do microfone em dBFS (inteiro), atualizado a cada volta da captura. Para o medidor da janela.
    pub mic_level: Arc<AtomicI32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Starting,
    Recording {
        width: u32,
        height: u32,
        encoder: EncoderKind,
    },
    /// Fonte perdida (UAC, troca de resolução, driver reiniciado). Tenta de novo sozinho.
    Recovering(String),
    /// Parou de vez: a janela capturada fechou. O buffer ainda pode ser salvo.
    SourceClosed,
}

#[derive(Debug)]
pub enum Event {
    State(State),
    /// Segue gravando sem som.
    AudioFailed,
    Saved(SavedClip),
    SaveFailed(SaveError),
    /// O disco não acompanhou e quadros foram descartados.
    Dropped {
        packets: usize,
    },
    /// O arquivo do buffer não pôde ser criado ou escrito.
    BufferFailed(io::Error),
}

type OnEvent = Arc<dyn Fn(Event) + Send + Sync>;

enum Command {
    Save(SaveRequest),
    SetAudio(AudioConfig),
    SetDuration(Duration),
    Stop,
}

struct SaveRequest {
    at_us: i64,
    folder: PathBuf,
    name: String,
}

/// Parar é soltar: o `Drop` espera as threads e os salvamentos em andamento.
pub struct Recorder {
    commands: Sender<Command>,
    capture: Option<JoinHandle<()>>,
}

impl Recorder {
    /// `on_event` roda nas threads do gravador: não bloquear nem soltar o `Recorder` ali dentro.
    pub fn start(config: Config, on_event: impl Fn(Event) + Send + Sync + 'static) -> io::Result<Self> {
        let (commands, receiver) = channel();
        let on_event: OnEvent = Arc::new(on_event);
        let capture =
            thread::Builder::new().name("captura".into()).spawn(move || run_capture(config, &receiver, &on_event))?;
        Ok(Self { commands, capture: Some(capture) })
    }

    /// Salva os últimos segundos até agora. O resultado chega por evento.
    pub fn save(&self, folder: PathBuf, name: String) -> Result<(), SaveError> {
        let request = SaveRequest { at_us: capture::now_us(), folder, name };
        self.commands.send(Command::Save(request)).map_err(|_| SaveError::NotRecording)
    }

    pub fn set_audio(&self, audio: AudioConfig) {
        let _ = self.commands.send(Command::SetAudio(audio));
    }

    /// Aumentar recomeça o buffer: o arquivo é dimensionado pela duração.
    pub fn set_duration(&self, duration: Duration) {
        let _ = self.commands.send(Command::SetDuration(duration));
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Stop);
        if let Some(thread) = self.capture.take() {
            let _ = thread.join();
        }
    }
}

// ---------- captura ----------

enum ToWriter {
    Video {
        data: Vec<u8>,
        pts_us: i64,
    },
    Audio(AudioSample),
    /// Encoder novo: o SPS muda, e o que já estava no buffer não toca junto.
    Reset {
        width: u32,
        height: u32,
        bitrate_bps: u32,
    },
    Duration(Duration),
    Save(SaveRequest),
}

/// Por que o laço de captura saiu.
enum Exit {
    Stop,
    SourceClosed,
    /// Reabrir a fonte, mantendo o encoder e o buffer se o tamanho não mudou.
    Reopen,
    /// Soltar tudo, inclusive o device.
    Restart(String),
}

struct Capture<'a> {
    config: Config,
    commands: &'a Receiver<Command>,
    on_event: &'a OnEvent,
    writer: SyncSender<ToWriter>,
    pending_saves: Vec<(Instant, SaveRequest)>,
    /// Pacotes descartados desde que a fila encheu; > 0 = esperando keyframe.
    dropped: usize,
    recording: Option<State>,
    stop: bool,
}

fn run_capture(config: Config, commands: &Receiver<Command>, on_event: &OnEvent) {
    on_event(Event::State(State::Starting));
    let (writer, receiver) = sync_channel(WRITER_QUEUE);
    let state = Writer::new(config.duration, on_event.clone());
    let thread = thread::Builder::new().name("escrita".into()).spawn(move || state.run(&receiver));
    let writer_thread = match thread {
        Ok(thread) => thread,
        Err(e) => return on_event(Event::BufferFailed(e)),
    };

    let mut capture = Capture {
        config,
        commands,
        on_event,
        writer,
        pending_saves: Vec::new(),
        dropped: 0,
        recording: None,
        stop: false,
    };
    capture.run();
    // Pedido feito logo antes de parar ainda vale.
    for (_, request) in std::mem::take(&mut capture.pending_saves) {
        let _ = capture.writer.send(ToWriter::Save(request));
    }
    drop(capture);
    let _ = writer_thread.join();
}

impl Capture<'_> {
    fn run(&mut self) {
        let mut native: Option<NativeRecorder> = None;
        let mut retry = RETRY_FIRST;
        while !self.stop {
            let exit = match self.open(&mut native) {
                Ok(recorder) => {
                    retry = RETRY_FIRST;
                    self.record(recorder)
                }
                Err(e) => Exit::Restart(e.to_string()),
            };
            let reason = match exit {
                Exit::Stop => return,
                Exit::SourceClosed => {
                    native = None;
                    self.emit(Event::State(State::SourceClosed));
                    while !self.stop {
                        self.wait(None);
                    }
                    break;
                }
                Exit::Reopen => "acesso à tela perdido".to_owned(),
                Exit::Restart(reason) => {
                    native = None;
                    reason
                }
            };
            self.emit(Event::State(State::Recovering(reason)));
            self.wait(Some(retry));
            retry = (retry * 2).min(RETRY_MAX);
        }
        drop(native);
    }

    fn open<'n>(&mut self, native: &'n mut Option<NativeRecorder>) -> Result<&'n mut NativeRecorder, capture::Error> {
        let fresh = native.is_none();
        let recorder = match native {
            Some(recorder) => recorder,
            None => native.insert(NativeRecorder::new()?),
        };
        let (width, height) = recorder.open_source(&self.config.source, self.config.cursor)?;
        if !recorder.has_encoder() {
            self.start_encoder(recorder, width, height)?;
        } else if let Some(state) = self.recording.clone() {
            self.emit(Event::State(state));
        }
        if fresh {
            self.start_audio(recorder);
        }
        Ok(recorder)
    }

    fn start_encoder(&mut self, recorder: &mut NativeRecorder, width: u32, height: u32) -> Result<(), capture::Error> {
        let Config { quality, fps, .. } = self.config;
        let bitrate_bps = quality.bitrate_bps(width, height, fps);
        let encoder = recorder.start_encoder(fps, bitrate_bps)?;
        let _ = self.writer.send(ToWriter::Reset { width, height, bitrate_bps });
        let state = State::Recording { width, height, encoder };
        self.recording = Some(state.clone());
        self.emit(Event::State(state));
        Ok(())
    }

    fn start_audio(&mut self, recorder: &mut NativeRecorder) {
        recorder.stop_audio();
        let audio = &self.config.audio;
        if (audio.system || audio.mic) && recorder.start_audio(audio).is_err() {
            self.emit(Event::AudioFailed);
        }
    }

    fn record(&mut self, recorder: &mut NativeRecorder) -> Exit {
        let tick_timeout = 1000 / self.config.fps.max(1);
        let mut last_keyframe = Instant::now();
        recorder.force_keyframe();
        loop {
            while let Ok(command) = self.commands.try_recv() {
                if let Command::SetAudio(audio) = command {
                    let restart = self.config.audio.needs_restart(&audio);
                    self.config.audio = audio;
                    if restart {
                        self.start_audio(recorder);
                    } else {
                        recorder.update_audio(&self.config.audio);
                    }
                } else {
                    self.handle(command);
                }
            }
            if self.stop {
                return Exit::Stop;
            }
            self.send_due_saves();

            let was_dropping = self.dropped > 0;
            let tick = recorder.tick(tick_timeout, |packet| self.forward(packet));
            self.config.mic_level.store(tick.mic_db as i32, Ordering::Relaxed);
            let mut keyframe = last_keyframe.elapsed() >= KEYFRAME_INTERVAL || (self.dropped > 0 && !was_dropping);
            match tick.result {
                TickResult::Frame | TickResult::Timeout => {}
                TickResult::Resized => {
                    if let Err(e) = self.start_encoder(recorder, tick.width, tick.height) {
                        return Exit::Restart(e.to_string());
                    }
                    keyframe = true;
                }
                TickResult::WindowClosed => return Exit::SourceClosed,
                TickResult::AccessLost => return Exit::Reopen,
                TickResult::DeviceLost => return Exit::Restart("driver de vídeo reiniciado".into()),
                TickResult::Error => return Exit::Restart("erro na captura".into()),
            }
            if keyframe {
                last_keyframe = Instant::now();
                recorder.force_keyframe();
            }
        }
    }

    /// Nunca espera o disco. Depois de um descarte, o vídeo só volta num keyframe.
    fn forward(&mut self, packet: Packet<'_>) {
        match packet {
            Packet::Audio { track, data, pts_us } => {
                let _ = self.writer.try_send(ToWriter::Audio(AudioSample { track, data: data.into(), pts_us }));
            }
            Packet::Video { data, .. } if self.dropped > 0 && !h264::is_keyframe(data) => self.dropped += 1,
            Packet::Video { data, pts_us } => {
                if self.writer.try_send(ToWriter::Video { data: data.to_vec(), pts_us }).is_err() {
                    self.dropped += 1;
                } else if self.dropped > 0 {
                    let packets = std::mem::take(&mut self.dropped);
                    self.emit(Event::Dropped { packets });
                }
            }
        }
    }

    fn handle(&mut self, command: Command) {
        match command {
            Command::Save(request) => self.pending_saves.push((Instant::now() + SAVE_DELAY, request)),
            Command::SetAudio(audio) => self.config.audio = audio,
            Command::SetDuration(duration) => {
                self.config.duration = duration;
                let _ = self.writer.send(ToWriter::Duration(duration));
            }
            Command::Stop => self.stop = true,
        }
    }

    fn send_due_saves(&mut self) {
        while self.pending_saves.first().is_some_and(|(due, _)| *due <= Instant::now()) {
            let (due, request) = self.pending_saves.remove(0);
            // Fila cheia: tenta na próxima volta, sem travar a captura.
            if let Err(TrySendError::Full(ToWriter::Save(request))) = self.writer.try_send(ToWriter::Save(request)) {
                self.pending_saves.insert(0, (due, request));
                return;
            }
        }
    }

    /// Sem captura rodando, espera por comando (até `limit`). O buffer continua podendo ser salvo.
    fn wait(&mut self, limit: Option<Duration>) {
        let deadline = limit.map(|limit| Instant::now() + limit);
        while !self.stop && deadline.is_none_or(|deadline| Instant::now() < deadline) {
            let save = self.pending_saves.first().map(|(due, _)| *due);
            let command = match [deadline, save].into_iter().flatten().min() {
                Some(until) => self.commands.recv_timeout(until.saturating_duration_since(Instant::now())),
                None => self.commands.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match command {
                Ok(command) => self.handle(command),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => self.stop = true,
            }
            self.send_due_saves();
        }
    }

    fn emit(&self, event: Event) {
        (self.on_event)(event);
    }
}

// ---------- escrita ----------

struct Writer {
    duration: Duration,
    on_event: OnEvent,
    ring: Option<Ring>,
    timeline: Timeline,
    sets: ParameterSets,
    size: (u32, u32),
    bitrate_bps: u32,
    frame: Vec<u8>,
    saves: Vec<JoinHandle<()>>,
}

impl Writer {
    fn new(duration: Duration, on_event: OnEvent) -> Self {
        Self {
            duration,
            on_event,
            ring: None,
            timeline: Timeline::default(),
            sets: ParameterSets::default(),
            size: (0, 0),
            bitrate_bps: 0,
            frame: Vec::new(),
            saves: Vec::new(),
        }
    }

    fn run(mut self, messages: &Receiver<ToWriter>) {
        for message in messages {
            match message {
                ToWriter::Video { data, pts_us } => self.video(&data, pts_us),
                ToWriter::Audio(sample) => self.timeline.push_audio(sample),
                ToWriter::Reset { width, height, bitrate_bps } => {
                    self.size = (width, height);
                    self.bitrate_bps = bitrate_bps;
                    self.reset();
                }
                ToWriter::Duration(duration) => {
                    let grew = duration > self.duration;
                    self.duration = duration;
                    if grew && self.ring.is_some() {
                        self.reset();
                    }
                }
                ToWriter::Save(request) => self.save(request),
            }
        }
        // Clipe em andamento termina antes de o app fechar.
        for save in self.saves {
            let _ = save.join();
        }
    }

    fn reset(&mut self) {
        self.timeline.clear();
        self.ring = None;
        match Ring::create(profile::ring_capacity(self.bitrate_bps, self.duration)) {
            Ok(ring) => self.ring = Some(ring),
            Err(e) => (self.on_event)(Event::BufferFailed(e)),
        }
    }

    fn video(&mut self, annex_b: &[u8], pts_us: i64) {
        let Some(ring) = &mut self.ring else { return };
        let keyframe = h264::to_avcc(annex_b, &mut self.sets, &mut self.frame);
        if self.frame.is_empty() {
            return;
        }
        match ring.write(&self.frame) {
            Ok(span) => {
                let sample = VideoSample { span, pts_us, keyframe };
                self.timeline.push_video(sample, self.duration + KEEP_MARGIN, ring.reader());
            }
            Err(e) => {
                // Um aviso só: sem anel, os próximos quadros são ignorados até recomeçar.
                self.ring = None;
                self.timeline.clear();
                (self.on_event)(Event::BufferFailed(e));
            }
        }
    }

    fn save(&mut self, request: SaveRequest) {
        self.saves.retain(|save| !save.is_finished());
        let snapshot = self.timeline.snapshot(request.at_us, self.duration);
        let (Some(snapshot), Some(ring), Some(avcc)) = (snapshot, &self.ring, self.sets.avcc_box()) else {
            return (self.on_event)(Event::SaveFailed(SaveError::Empty));
        };
        let ring = ring.reader().clone();
        let format = VideoFormat { width: self.size.0, height: self.size.1, avcc };
        let on_event = self.on_event.clone();
        let thread = thread::Builder::new().name("salvamento".into()).spawn(move || {
            on_event(match save::save(&snapshot, &ring, format, &request.folder, &request.name) {
                Ok(clip) => Event::Saved(clip),
                Err(e) => Event::SaveFailed(e),
            });
        });
        match thread {
            Ok(thread) => self.saves.push(thread),
            Err(e) => (self.on_event)(Event::SaveFailed(e.into())),
        }
    }
}
