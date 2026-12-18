//! Comandos da janela: validam e repassam. Clipe chega sempre pelo nome, nunca por caminho.

use std::{
    io,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use clip_core::{
    capture::{self, AudioTrack},
    library, reader,
    trim::{self, AudioChoice},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

use crate::core::{
    control::{Control, Status},
    settings::{self, Settings},
};

#[derive(Serialize)]
pub struct SettingsView {
    #[serde(flatten)]
    settings: Settings,
    /// Pasta em uso, já resolvida.
    folder: PathBuf,
}

#[tauri::command]
pub fn settings_get(app: AppHandle, control: State<'_, Control>) -> SettingsView {
    let settings = control.settings();
    let folder = settings.output.resolve(&app);
    SettingsView { settings, folder }
}

/// `patch` traz só o que muda: `{ "recording": { "fps": 30 } }`.
#[tauri::command(async)]
pub fn settings_update(control: State<'_, Control>, patch: Value) -> Result<(), String> {
    control.change(patch)
}

#[tauri::command]
pub fn recorder_status(control: State<'_, Control>) -> Status {
    control.status()
}

#[tauri::command]
pub fn recorder_save(control: State<'_, Control>) {
    control.save();
}

#[tauri::command]
pub fn mic_level(control: State<'_, Control>) -> i32 {
    control.mic_level()
}

#[derive(Serialize)]
pub struct MonitorView {
    id: String,
    name: String,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    primary: bool,
}

#[tauri::command(async)]
pub fn monitors_list() -> Vec<MonitorView> {
    let displays = capture::list_displays().into_iter().enumerate().map(|(index, d)| MonitorView {
        id: d.id,
        name: if d.name.is_empty() { format!("Monitor {}", index + 1) } else { d.name },
        x: d.x,
        y: d.y,
        width: d.width,
        height: d.height,
        // O principal do Windows fica sempre na origem.
        primary: (d.x, d.y) == (0, 0),
    });
    displays.collect()
}

#[derive(Serialize)]
pub struct AudioAppView {
    exe: String,
    name: String,
    active: bool,
    muted: bool,
}

/// Programas com som aberto agora, mais os silenciados que não estão rodando.
#[tauri::command(async)]
pub fn audio_apps_list(control: State<'_, Control>) -> Vec<AudioAppView> {
    let recording = control.settings().recording;
    let is_muted = |exe: &str| recording.muted_apps.iter().any(|muted| muted.eq_ignore_ascii_case(exe));
    let running = capture::list_audio_apps().into_iter();
    let mut apps: Vec<AudioAppView> = running
        // Estes obedecem à opção de retorno do microfone.
        .filter(|app| recording.mic_return || !settings::is_mic_return(&app.exe))
        .map(|app| AudioAppView { muted: is_muted(&app.exe), exe: app.exe, name: app.name, active: app.active })
        .collect();
    for exe in &recording.muted_apps {
        if !apps.iter().any(|app| app.exe.eq_ignore_ascii_case(exe)) {
            apps.push(AudioAppView { exe: exe.clone(), name: String::new(), active: false, muted: true });
        }
    }
    for app in &mut apps {
        if app.name.is_empty() {
            app.name = Path::new(&app.exe).file_stem().unwrap_or_default().to_string_lossy().into_owned();
        }
    }
    apps.sort_by_key(|app| app.name.to_lowercase());
    apps
}

#[tauri::command(async)]
pub fn folder_pick(window: WebviewWindow, app: AppHandle, control: State<'_, Control>) -> Result<(), String> {
    let current = folder(&app, &control);
    let dialog = app.dialog().file().set_title("Pasta dos clipes").set_directory(current).set_parent(&window);
    let Some(picked) = dialog.blocking_pick_folder() else { return Ok(()) };
    let picked = picked.into_path().map_err(|_| "Escolha uma pasta deste computador.")?;
    control.change(json!({ "output": { "folder": picked } }))
}

#[tauri::command(async)]
pub fn folder_open(app: AppHandle, control: State<'_, Control>) -> Result<(), String> {
    let folder = folder(&app, &control);
    std::fs::create_dir_all(&folder).map_err(|e| format!("A pasta não pôde ser criada: {e}"))?;
    explorer(&format!("\"{}\"", folder.display()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipView {
    name: String,
    size: u64,
    /// Quando foi salvo.
    created_ms: u64,
    modified_ms: u64,
    /// `null` = o app não consegue abrir este arquivo.
    duration_sec: Option<f64>,
}

#[tauri::command(async)]
pub fn clips_list(app: AppHandle, control: State<'_, Control>) -> Result<Vec<ClipView>, String> {
    let entries = library::list(&folder(&app, &control)).map_err(|e| format!("A pasta não pôde ser lida: {e}"))?;
    let ms = |time: SystemTime| time.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    let clips = entries.into_iter().map(|entry| ClipView {
        name: entry.name,
        size: entry.size,
        created_ms: ms(entry.created),
        modified_ms: ms(entry.modified),
        duration_sec: entry.duration.map(|d| d.as_secs_f64()),
    });
    Ok(clips.collect())
}

/// Do que o editor mostra: o original, se o clipe já for um corte.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipInfo {
    width: u32,
    height: u32,
    has_audio: bool,
    /// Dá para separar o som dos programas do microfone.
    separate_audio: bool,
    edit: Option<EditView>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditView {
    /// Para `clip://localhost/original/<nome>`.
    original: String,
    start_sec: f64,
    end_sec: f64,
    apps: bool,
    mic: bool,
}

#[tauri::command(async)]
pub fn clip_info(app: AppHandle, control: State<'_, Control>, name: String) -> Result<ClipInfo, String> {
    let open = |path: &Path| reader::read(path).map_err(|e| format!("O clipe não abriu: {e}."));
    let clip = open(&clip(&app, &control, &name)?)?;
    let (clip, edit) = match trim::edit_of(&folder(&app, &control), &clip) {
        Some((edit, original)) => (open(&original)?, Some(edit)),
        None => (clip, None),
    };
    let has = |kind| clip.audio.iter().any(|a| a.kind == kind);
    let edit = edit.map(|edit| EditView {
        start_sec: edit.start.as_secs_f64(),
        end_sec: edit.end.as_secs_f64(),
        apps: matches!(edit.audio, AudioChoice::All | AudioChoice::Apps),
        mic: matches!(edit.audio, AudioChoice::All | AudioChoice::Mic),
        original: edit.original,
    });
    Ok(ClipInfo {
        width: clip.format.width,
        height: clip.format.height,
        has_audio: !clip.audio.is_empty(),
        separate_audio: has(AudioTrack::Apps) && has(AudioTrack::Mic),
        edit,
    })
}

#[tauri::command(async)]
pub fn clip_rename(
    app: AppHandle,
    control: State<'_, Control>,
    name: String,
    new_name: String,
) -> Result<String, String> {
    library::rename(&folder(&app, &control), &name, &new_name).map_err(|e| match e.kind() {
        io::ErrorKind::AlreadyExists => "Já existe um clipe com esse nome.".to_owned(),
        _ => format!("O clipe não foi renomeado: {e}."),
    })
}

/// Um corte leva junto o original guardado.
#[tauri::command(async)]
pub fn clip_recycle(app: AppHandle, control: State<'_, Control>, name: String) -> Result<(), String> {
    let path = clip(&app, &control, &name)?;
    let files = trim::files_of(&folder(&app, &control), &path);
    if files.iter().all(|file| capture::recycle(file)) {
        Ok(())
    } else {
        Err("O clipe não foi para a lixeira. Ele pode estar aberto em outro programa.".into())
    }
}

#[tauri::command(async)]
pub fn clip_show(app: AppHandle, control: State<'_, Control>, name: String) -> Result<(), String> {
    explorer(&format!("/select,\"{}\"", clip(&app, &control, &name)?.display()))
}

/// No player padrão do Windows.
#[tauri::command(async)]
pub fn clip_open(app: AppHandle, control: State<'_, Control>, name: String) -> Result<(), String> {
    explorer(&format!("\"{}\"", clip(&app, &control, &name)?.display()))
}

/// Trecho do original (ou do próprio clipe, se ele não for um corte) e som que fica.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cut {
    start_sec: f64,
    end_sec: f64,
    apps: bool,
    mic: bool,
}

impl Cut {
    fn parts(&self) -> Result<(Duration, Duration, AudioChoice), String> {
        let audio = match (self.apps, self.mic) {
            (true, true) => AudioChoice::All,
            (true, false) => AudioChoice::Apps,
            (false, true) => AudioChoice::Mic,
            (false, false) => AudioChoice::None,
        };
        let instant = |seconds| Duration::try_from_secs_f64(seconds).map_err(|_| "Corte inválido.");
        Ok((instant(self.start_sec)?, instant(self.end_sec)?, audio))
    }
}

/// Troca o clipe pelo corte, guardando o original para editar de novo. O clipe inteiro desfaz.
#[tauri::command(async)]
pub fn clip_edit(app: AppHandle, control: State<'_, Control>, name: String, cut: Cut) -> Result<(), String> {
    let (start, end, audio) = cut.parts()?;
    trim::edit(&folder(&app, &control), &name, start, end, audio).map_err(|e| format!("O corte não foi salvo: {e}."))
}

/// Salva o corte como clipe à parte e devolve o nome dele.
#[tauri::command(async)]
pub fn clip_copy(
    app: AppHandle,
    control: State<'_, Control>,
    name: String,
    new_name: String,
    cut: Cut,
) -> Result<String, String> {
    let (start, end, audio) = cut.parts()?;
    let folder = folder(&app, &control);
    let path = clip(&app, &control, &name)?;
    let source = reader::read(&path)
        .ok()
        .and_then(|clip| trim::edit_of(&folder, &clip))
        .map_or(path, |(_, original)| original);
    let copy = trim::trim(&source, &folder, &new_name, start, end, audio)
        .map_err(|e| format!("A cópia não foi salva: {e}."))?;
    Ok(copy.file_name().unwrap_or_default().to_string_lossy().into_owned())
}

fn folder(app: &AppHandle, control: &Control) -> PathBuf {
    control.settings().output.resolve(app)
}

/// Caminho de um clipe que existe na pasta.
fn clip(app: &AppHandle, control: &Control, name: &str) -> Result<PathBuf, String> {
    library::resolve(&folder(app, control), name)
        .filter(|path| path.is_file())
        .ok_or_else(|| "O clipe não está mais na pasta.".into())
}

/// `raw`: o Explorador não segue as regras comuns de aspas. Nome de arquivo no Windows não tem aspas.
fn explorer(raw: &str) -> Result<(), String> {
    Command::new("explorer").raw_arg(raw).spawn().map(drop).map_err(|e| format!("O Explorador não abriu: {e}"))
}
