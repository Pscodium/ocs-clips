//! A captura acompanha a fonte? Captura e codifica de verdade, com a mesma divisão de threads do app:
//! esta thread captura e outra escreve.

use std::{
    fs::{self, File},
    io::{BufWriter, Write},
    path::PathBuf,
    sync::mpsc::{sync_channel, TrySendError},
    thread,
    time::{Duration, Instant},
};

use clip_core::{
    capture::{list_monitors, AudioConfig, NativeRecorder, Packet, ProcessStats, Source, TickResult},
    h264,
    profile::{Quality, KEYFRAME_INTERVAL},
};

use crate::{args::Args, frames, gamesim::Gamesim, report::Report};

/// Pacotes em trânsito até o disco. ~2 s de folga; encher é reprovação, não espera.
const WRITER_QUEUE: usize = 128;
const BASELINE: Duration = Duration::from_secs(4);

pub fn run(mut args: Args) -> Result<bool, String> {
    let seconds: u32 = args.number("--seconds", 10)?;
    let fps: u32 = args.number("--fps", 60)?;
    let load: u32 = args.number("--load", 0)?;
    let gamesim = args.option("--gamesim")?;
    let keep = args.option("--keep")?;
    let audio = !args.flag("--no-audio");
    let borderless = args.flag("--borderless");
    let cursor = !args.flag("--no-cursor");
    let quality = match args.option("--quality")?.as_deref() {
        None | Some("high") => Quality::High,
        Some("max") => Quality::Max,
        Some(other) => return Err(format!("--quality: {other}")),
    };
    let window_source = match args.option("--source")?.as_deref() {
        None | Some("monitor") => false,
        Some("window") => true,
        Some(other) => return Err(format!("--source: {other}")),
    };
    args.finish()?;
    if window_source && gamesim.is_none() {
        return Err("--source window precisa de --gamesim".into());
    }

    let folder = OutputFolder::new(keep)?;
    let video_path = folder.path.join("encode.h264");

    let baseline_start = Instant::now();
    let game = gamesim.map(|exe| Gamesim::start(&exe, load, seconds + 20, borderless)).transpose()?;
    if game.is_some() {
        thread::sleep(BASELINE);
    }
    let baseline_end = Instant::now();

    let (source, offset) = match &game {
        Some(game) if window_source => {
            let w = game.window;
            (Source::Window(w.hwnd), (w.client_x - w.frame_x, w.client_y - w.frame_y))
        }
        Some(game) => (Source::PrimaryMonitor, (game.window.client_x, game.window.client_y)),
        None => (Source::PrimaryMonitor, (0, 0)),
    };

    let idle = ProcessStats::now();
    let mut recorder = NativeRecorder::new().map_err(|e| e.to_string())?;
    let (width, height) = recorder.open_source(source, cursor).map_err(|e| e.to_string())?;
    let bitrate = quality.bitrate_bps(width, height, fps);
    let encoder = recorder.start_encoder(fps, bitrate).map_err(|e| e.to_string())?;
    if audio {
        // Microfone nunca: só com pedido do usuário, no comando `audio`.
        let config = AudioConfig { system: true, mic: false, mic_denoise: false };
        recorder.start_audio(config).map_err(|e| e.to_string())?;
    }

    let (sender, receiver) = sync_channel::<Vec<u8>>(WRITER_QUEUE);
    let file = File::create(&video_path).map_err(|e| format!("{}: {e}", video_path.display()))?;
    let writer = thread::spawn(move || {
        let mut file = BufWriter::with_capacity(1 << 20, file);
        for packet in receiver {
            file.write_all(&packet)?;
        }
        file.flush()
    });

    let start = Instant::now();
    let length = Duration::from_secs(seconds.into());
    let cpu_start = ProcessStats::now().cpu_ms;
    let tick_timeout = 1000 / fps.max(1);
    let mut run = Run::default();
    let mut last_keyframe = start;
    let mut stopped_by = None;

    while start.elapsed() < length {
        if last_keyframe.elapsed() >= KEYFRAME_INTERVAL {
            last_keyframe = Instant::now();
            recorder.force_keyframe();
        }
        let tick = recorder.tick(tick_timeout, |packet| match packet {
            Packet::Video { data, pts_us } => {
                run.on_video(data, pts_us);
                if let Err(TrySendError::Full(_)) = sender.try_send(data.to_vec()) {
                    run.dropped += 1;
                }
            }
            Packet::Audio { .. } => run.audio_packets += 1,
        });
        match tick.result {
            TickResult::Frame => {
                run.frames += 1;
                run.minor += usize::from(tick.minor);
            }
            TickResult::Timeout => run.idle_encodes += usize::from(tick.encode_us.is_some()),
            other => {
                stopped_by = Some(other);
                break;
            }
        }
        if run.frames == 1 && tick.result == TickResult::Frame {
            run.first_frame_encoded = tick.encode_us.is_some();
        }
        run.encode_us.extend(tick.encode_us);
        run.latency_us.extend(tick.latency_us);
    }

    let elapsed = start.elapsed().as_secs_f64();
    let recording = ProcessStats::now();
    let end = Instant::now();
    let audio_stats = recorder.take_audio_stats();
    drop(recorder);
    drop(sender);
    writer.join().map_err(|_| "a thread de escrita caiu")?.map_err(|e| format!("escrita: {e}"))?;
    let after = ProcessStats::now();

    let mut report = Report::new("encode")
        .text("source", if window_source { "window" } else { "monitor" })
        .text("encoder", format!("{encoder:?}"))
        .value("width", width)
        .value("height", height)
        .decimal("target_mbps", f64::from(bitrate) / 1e6)
        .decimal("seconds", elapsed)
        .decimal("captured_per_s", run.frames as f64 / elapsed)
        .decimal("minor_per_s", run.minor as f64 / elapsed)
        .decimal("video_per_s", run.video_packets as f64 / elapsed)
        .decimal("mbps", run.video_bytes as f64 * 8.0 / elapsed / 1e6)
        .value("idle_encodes", run.idle_encodes)
        .value("keyframes", run.keyframes)
        .value("first_frame_encoded", run.first_frame_encoded)
        .decimal("max_gap_ms", run.max_gap_us as f64 / 1000.0)
        .decimal("encode_p50_ms", percentile(&mut run.encode_us, 0.50))
        .decimal("encode_p99_ms", percentile(&mut run.encode_us, 0.99))
        .decimal("encode_max_ms", percentile(&mut run.encode_us, 1.0))
        .decimal("latency_p50_ms", percentile(&mut run.latency_us, 0.50))
        .decimal("latency_max_ms", percentile(&mut run.latency_us, 1.0))
        .value("writer_dropped", run.dropped)
        .decimal("audio_per_s", run.audio_packets as f64 / elapsed)
        .value("audio_late_samples", audio_stats.late_samples)
        .decimal("cpu_core_percent", (recording.cpu_ms - cpu_start) / elapsed / 10.0)
        .memory("idle", idle)
        .memory("recording", recording)
        .memory("after", after);

    let mut passed = stopped_by.is_none()
        && run.first_frame_encoded
        && run.dropped == 0
        && audio_stats.late_samples == 0
        && run.keyframes as u32 + 1 >= seconds / KEYFRAME_INTERVAL.as_secs() as u32;
    if let Some(result) = stopped_by {
        report = report.text("stopped_by", format!("{result:?}"));
    }

    if let Some(game) = game {
        let before = game.average_fps(baseline_start, baseline_end);
        let during = game.average_fps(start, end);
        drop(game);
        // Monitor à esquerda ou acima do principal teria coordenada negativa, mas o gamesim abre no
        // principal, cuja origem é (0,0).
        let frames = frames::count(&video_path, offset.0, offset.1)?;
        // No monitor, outra coisa mudando na tela repete o número do jogo sem ser erro de captura.
        passed &= frames.skipped_within_goal() && (!window_source || frames.duplicates <= run.idle_encodes);
        report = frames
            .report(report)
            .value("game_load", load)
            .value("borderless", borderless)
            .decimal("game_fps_before", before)
            .decimal("game_fps_during", during)
            .value("monitors", list_monitors().len());
    }
    report.print(passed);
    Ok(passed)
}

#[derive(Default)]
struct Run {
    frames: usize,
    minor: usize,
    /// Codificados sem quadro novo: keyframe pedido ou imagem que a cota tinha recusado.
    idle_encodes: usize,
    video_packets: usize,
    video_bytes: usize,
    keyframes: usize,
    audio_packets: usize,
    dropped: usize,
    first_frame_encoded: bool,
    last_pts_us: Option<i64>,
    max_gap_us: i64,
    encode_us: Vec<u32>,
    latency_us: Vec<u32>,
}

impl Run {
    fn on_video(&mut self, data: &[u8], pts_us: i64) {
        self.video_packets += 1;
        self.video_bytes += data.len();
        self.keyframes += usize::from(h264::is_keyframe(data));
        if let Some(last) = self.last_pts_us.replace(pts_us) {
            self.max_gap_us = self.max_gap_us.max(pts_us - last);
        }
    }
}

/// Percentil em milissegundos.
fn percentile(us: &mut [u32], fraction: f64) -> f64 {
    us.sort_unstable();
    let index = ((us.len() as f64 * fraction) as usize).min(us.len().saturating_sub(1));
    us.get(index).map_or(0.0, |us| f64::from(*us) / 1000.0)
}

/// Pasta temporária apagada ao sair (o vídeo mostra a tela do usuário), ou a do `--keep`.
pub struct OutputFolder {
    pub path: PathBuf,
    temporary: bool,
}

impl OutputFolder {
    pub fn new(keep: Option<String>) -> Result<Self, String> {
        let temporary = keep.is_none();
        let name = format!("clips-sim-{}", std::process::id());
        let path = keep.map_or_else(|| std::env::temp_dir().join(name), PathBuf::from);
        fs::create_dir_all(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Self { path, temporary })
    }
}

impl Drop for OutputFolder {
    fn drop(&mut self) {
        if self.temporary {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}
