//! Dono do gravador e das configurações. Tudo que muda estado passa por uma thread só: ligar, desligar
//! e trocar atalho podem demorar, e a thread principal não espera por eles.

use std::{
    io,
    path::PathBuf,
    sync::{
        atomic::{AtomicI32, Ordering},
        mpsc::{channel, Receiver, Sender},
        Arc, Mutex, MutexGuard,
    },
    thread,
};

use clip_core::{
    capture::{self, EncoderKind},
    recorder::{Config, Event, Recorder, State},
    save::{self, SaveError},
};
use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::Shortcut;
use tauri_plugin_notification::NotificationExt;

use super::{
    hotkeys, log,
    settings::{Recording, Settings},
    sound, tray,
};
use crate::platform;

pub enum Command {
    /// Sem resposta pedida, o erro vira notificação.
    Change(Value, Option<Sender<Result<(), String>>>),
    Save,
    Failed(String),
    /// Solta o gravador, avisa quando terminou e deixa as configurações como estão.
    Suspend(Sender<()>),
    Resume,
    Quit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    #[default]
    Off,
    Starting,
    Recording,
    Recovering,
    Failed,
}

/// O que a bandeja e a janela mostram.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub phase: Phase,
    /// Motivo de `recovering` e `failed`.
    detail: Option<String>,
    width: u32,
    height: u32,
    encoder: Option<&'static str>,
    audio_failed: bool,
    shortcut_error: Option<String>,
}

/// Nível do microfone sem gravação ou sem som.
const SILENCE_DB: i32 = -100;

pub struct Control {
    commands: Sender<Command>,
    path: PathBuf,
    settings: Mutex<Settings>,
    status: Mutex<Status>,
    mic_level: Arc<AtomicI32>,
}

impl Control {
    pub fn manage(app: &AppHandle, path: PathBuf) -> Receiver<Command> {
        let (commands, receiver) = channel();
        let settings = Mutex::new(Settings::load(&path));
        let mic_level = Arc::new(AtomicI32::new(SILENCE_DB));
        app.manage(Self { commands, path, settings, status: Mutex::default(), mic_level });
        receiver
    }

    pub fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }

    pub fn status(&self) -> Status {
        lock(&self.status).clone()
    }

    /// Em dBFS, já com ganho e redução de ruído.
    pub fn mic_level(&self) -> i32 {
        self.mic_level.load(Ordering::Relaxed)
    }

    /// Espera o resultado: não chamar da thread principal.
    pub fn change(&self, patch: Value) -> Result<(), String> {
        let (reply, result) = channel();
        self.send(Command::Change(patch, Some(reply)));
        result.recv().unwrap_or_else(|_| Err("O app está encerrando.".into()))
    }

    pub fn toggle_recording(&self) {
        let enabled = !self.settings().recording.enabled;
        self.send(Command::Change(json!({ "recording": { "enabled": enabled } }), None));
    }

    pub fn save(&self) {
        self.send(Command::Save);
    }

    pub fn is_recording(&self) -> bool {
        !matches!(self.status().phase, Phase::Off | Phase::Failed)
    }

    /// Para a gravação até `resume` e espera os salvamentos. Não chamar da thread principal.
    pub fn suspend(&self) {
        let (done, wait) = channel();
        self.send(Command::Suspend(done));
        let _ = wait.recv();
    }

    pub fn resume(&self) {
        self.send(Command::Resume);
    }

    /// Para a gravação com ordem e encerra o processo.
    pub fn quit(&self) {
        self.send(Command::Quit);
    }

    fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    fn set_status(&self, app: &AppHandle, change: impl FnOnce(&mut Status)) {
        change(&mut lock(&self.status));
        publish(app);
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// Não espera a thread principal, que pode estar ocupada: quem chama segue na hora.
fn publish(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        tray::refresh(&handle);
        let _ = handle.emit("recorder-state", handle.state::<Control>().status());
    });
}

/// Resultado de um salvamento: aviso no canto da tela, se a janela não estiver na frente, e evento para
/// ela. Falha aparece mesmo com o aviso desligado.
fn announce(app: &AppHandle, saved: Result<String, String>) {
    let focused = app.get_webview_window("main").is_some_and(|w| w.is_focused().unwrap_or(false));
    let popup = app.state::<Control>().settings().app.save_popup || saved.is_err();
    match &saved {
        Ok(name) => {
            let title = name.strip_suffix(".mp4").unwrap_or(name);
            if popup && !focused {
                capture::toast("Clipe salvo", title, true);
            }
            let _ = app.emit("clip-saved", name);
        }
        Err(e) => {
            log::error(&format!("[save] {e}"));
            if !focused {
                capture::toast("O clipe não foi salvo", e, false);
            }
            let _ = app.emit("clip-failed", e);
        }
    }
}

fn notify(app: &AppHandle, text: &str) {
    log::error(&format!("[app] aviso: {text}"));
    if let Err(e) = app.notification().builder().title("OCS Clips").body(text).show() {
        log::error(&format!("[app] notificação: {e}"));
    }
}

pub fn spawn(app: &AppHandle, receiver: Receiver<Command>) -> io::Result<()> {
    let worker = Worker { app: app.clone(), recorder: None, shortcut: None };
    thread::Builder::new().name("controle".into()).spawn(move || worker.run(&receiver))?;
    Ok(())
}

struct Worker {
    app: AppHandle,
    recorder: Option<Recorder>,
    shortcut: Option<Shortcut>,
}

impl Worker {
    fn run(mut self, receiver: &Receiver<Command>) {
        let settings = self.control().settings();
        self.sync_autostart(settings.app.autostart);
        if settings.recording.enabled {
            if let Err(e) = self.set_shortcut(&settings.recording) {
                notify(&self.app, &e);
            }
            self.start(&settings.recording);
        }
        for command in receiver {
            match command {
                Command::Change(patch, reply) => {
                    let result = self.change(&patch);
                    if let Some(reply) = reply {
                        let _ = reply.send(result);
                    } else if let Err(e) = result {
                        notify(&self.app, &e);
                    }
                }
                Command::Save => self.save(),
                Command::Failed(reason) => self.fail(reason),
                Command::Suspend(done) => {
                    self.stop(|_| {});
                    let _ = done.send(());
                }
                Command::Resume => {
                    let recording = self.control().settings().recording;
                    if recording.enabled {
                        self.start(&recording);
                    }
                }
                Command::Quit => break,
            }
        }
        // Espera salvamentos em andamento: nada fica pela metade.
        self.recorder = None;
        log::info("[app] encerrado");
        self.app.exit(0);
    }

    fn control(&self) -> tauri::State<'_, Control> {
        self.app.state()
    }

    fn change(&mut self, patch: &Value) -> Result<(), String> {
        let old = self.control().settings();
        let (next, rejected) = old.merge(patch);
        if !rejected.is_empty() {
            return Err(format!("Valor inválido em {}.", rejected.join(", ")));
        }
        if next == old {
            return Ok(());
        }
        if next.app.autostart != old.app.autostart {
            let launcher = self.app.autolaunch();
            let result = if next.app.autostart { launcher.enable() } else { launcher.disable() };
            result.map_err(|e| format!("Não foi possível mudar o início com o Windows: {e}"))?;
        }
        let shortcut = self.set_shortcut(&next.recording);
        if next.recording.shortcut != old.recording.shortcut {
            shortcut?;
        } else if let Err(e) = shortcut {
            // Só ligou a gravação: grava mesmo sem atalho, com a bandeja como alternativa.
            notify(&self.app, &e);
        }

        *lock(&self.control().settings) = next.clone();
        let saved = next.save(&self.control().path);
        self.apply_recording(&old.recording, &next.recording);
        let _ = self.app.emit("settings-changed", ());
        publish(&self.app);
        saved.map_err(|e| format!("A mudança vale até fechar o app, mas não foi gravada: {e}"))
    }

    fn set_shortcut(&mut self, recording: &Recording) -> Result<(), String> {
        let wanted = recording.enabled.then_some(recording.shortcut.as_str());
        let result = hotkeys::replace(&self.app, &mut self.shortcut, wanted);
        // Troca recusada mantém o atalho antigo, então só é um problema se não há nenhum.
        let error = result.clone().err().filter(|_| self.shortcut.is_none());
        lock(&self.control().status).shortcut_error = error;
        result
    }

    /// `enable` é refeito a cada início para corrigir o caminho se o app mudou de pasta.
    fn sync_autostart(&self, wanted: bool) {
        let launcher = self.app.autolaunch();
        let result = if wanted {
            launcher.enable()
        } else if launcher.is_enabled().unwrap_or(false) {
            launcher.disable()
        } else {
            return;
        };
        if let Err(e) = result {
            log::error(&format!("[app] início com o Windows: {e}"));
        }
    }

    fn apply_recording(&mut self, old: &Recording, new: &Recording) {
        if !new.enabled {
            if old.enabled {
                self.stop(|_| {});
            }
            return;
        }
        let restart = !old.enabled || new.quality != old.quality || new.fps != old.fps || new.monitor != old.monitor;
        match &self.recorder {
            Some(recorder) if !restart => {
                if new.audio() != old.audio() {
                    lock(&self.control().status).audio_failed = false;
                    recorder.set_audio(new.audio());
                }
                if new.duration_sec != old.duration_sec {
                    recorder.set_duration(new.duration());
                }
            }
            // Depois de uma falha, só desligar e ligar (ou trocar qualidade) tenta de novo.
            None if !restart => {}
            _ => self.start(new),
        }
    }

    fn start(&mut self, recording: &Recording) {
        self.recorder = None;
        let config = Config {
            source: recording.source(),
            cursor: true,
            quality: recording.quality(),
            fps: recording.fps,
            audio: recording.audio(),
            duration: recording.duration(),
            mic_level: self.control().mic_level.clone(),
        };
        let app = self.app.clone();
        match Recorder::start(config, move |event| on_event(&app, event)) {
            Ok(recorder) => self.recorder = Some(recorder),
            Err(e) => self.fail(e.to_string()),
        }
    }

    fn stop(&mut self, status: impl FnOnce(&mut Status)) {
        self.recorder = None;
        log::info("[capture] desligado");
        self.control().mic_level.store(SILENCE_DB, Ordering::Relaxed);
        self.control().set_status(&self.app, |current| {
            *current = Status { shortcut_error: current.shortcut_error.take(), ..Status::default() };
            status(current);
        });
        platform::trim_working_set();
    }

    fn fail(&mut self, reason: String) {
        notify(&self.app, &format!("A gravação parou: {reason}. Desligue e ligue de novo para tentar outra vez."));
        self.stop(|status| {
            status.phase = Phase::Failed;
            status.detail = Some(reason);
        });
    }

    fn save(&self) {
        // Nome antes de tudo: é o programa que estava na frente no instante do atalho.
        let name = save::clip_name();
        let folder = self.control().settings().output.resolve(&self.app);
        let result = self.recorder.as_ref().ok_or(SaveError::NotRecording).and_then(|r| r.save(folder, name));
        if let Err(e) = result {
            announce(&self.app, Err(capitalize(&format!("{e}."))));
        }
    }
}

/// Roda nas threads do gravador: não espera ninguém.
fn on_event(app: &AppHandle, event: Event) {
    let control = app.state::<Control>();
    match event {
        Event::State(state) => {
            log::info(&format!("[capture] {state:?}"));
            control.set_status(app, |status| set_phase(status, state));
        }
        Event::AudioFailed => {
            log::error("[audio] não abriu; gravando sem som");
            control.set_status(app, |status| status.audio_failed = true);
        }
        Event::Saved(clip) => {
            sound::saved();
            log::info(&format!(
                "[save] {:.1} s, {:.1} MB em {} ms",
                clip.duration.as_secs_f32(),
                clip.size as f64 / f64::from(1 << 20),
                clip.took.as_millis()
            ));
            let name = clip.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            announce(app, Ok(name));
        }
        Event::SaveFailed(e) => announce(app, Err(capitalize(&format!("{e}.")))),
        Event::Dropped { packets } => log::error(&format!("[ring] disco lento: {packets} quadros descartados")),
        Event::BufferFailed(e) => control.send(Command::Failed(format!("o buffer em disco falhou ({e})"))),
    }
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

fn set_phase(status: &mut Status, state: State) {
    status.detail = None;
    match state {
        State::Starting => {
            status.phase = Phase::Starting;
            status.audio_failed = false;
        }
        State::Recording { width, height, encoder } => {
            status.phase = Phase::Recording;
            (status.width, status.height) = (width, height);
            status.encoder = Some(match encoder {
                EncoderKind::Nvenc => "NVENC",
                EncoderKind::HardwareMft => "GPU",
                EncoderKind::Cpu => "CPU",
            });
        }
        State::Recovering(reason) => {
            status.phase = Phase::Recovering;
            status.detail = Some(reason);
        }
        State::SourceClosed => status.phase = Phase::Off,
    }
}
