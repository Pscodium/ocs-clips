//! Atualização pelo GitHub Releases (`latest.json`): uma checagem ~30 s depois de abrir e outras quando o
//! usuário pede, na bandeja ou no botão da janela. Nada periódico. Com a janela aberta, quem mostra a
//! versão nova é ela; sem janela, um diálogo nativo, sem webview.

use std::{
    error::Error,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    thread,
    time::Duration,
};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::{Update, UpdaterExt};

use super::{control::Control, log};
use crate::platform;

const STARTUP_DELAY: Duration = Duration::from_secs(30);
const MAX_NOTES_CHARS: usize = 1200;

static CHECKING: AtomicBool = AtomicBool::new(false);
/// Versão nova achada e ainda não instalada: a janela pode abrir depois e mostrar.
static PENDING: Mutex<Option<Update>> = Mutex::new(None);

/// O que a janela mostra de uma versão nova.
#[derive(Clone, Serialize)]
pub struct UpdateView {
    version: String,
    current: String,
    notes: String,
}

impl UpdateView {
    fn of(update: &Update) -> Self {
        Self {
            version: update.version.clone(),
            current: update.current_version.clone(),
            notes: plain_notes(update.body.as_deref().unwrap_or_default()),
        }
    }
}

fn pending() -> std::sync::MutexGuard<'static, Option<Update>> {
    PENDING.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn check_on_startup(app: &AppHandle) {
    if !cfg!(debug_assertions) {
        spawn(app, STARTUP_DELAY, false);
    }
}

/// Pedido na bandeja: sempre dá um retorno.
pub fn check_now(app: &AppHandle) {
    spawn(app, Duration::ZERO, true);
}

fn spawn(app: &AppHandle, delay: Duration, manual: bool) {
    let app = app.clone();
    let _ = thread::Builder::new().name("atualização".into()).spawn(move || {
        thread::sleep(delay);
        check(&app, manual);
    });
}

/// Bloqueia em diálogo e download: nunca na thread principal.
fn check(app: &AppHandle, mut manual: bool) {
    if CHECKING.swap(true, Ordering::SeqCst) {
        return;
    }
    if let Err(e) = tauri::async_runtime::block_on(run(app, &mut manual)) {
        log::error(&format!("[app] atualização: {e}"));
        if manual {
            inform(app, MessageDialogKind::Error, "Não foi possível atualizar. Confira a internet e tente de novo.");
        }
    }
    CHECKING.store(false, Ordering::SeqCst);
    // HTTP e TLS deixam alguns MB residentes.
    if app.webview_windows().is_empty() && !app.state::<Control>().is_recording() {
        platform::trim_working_set();
    }
}

/// `manual` passa a valer quando o usuário aceita: dali em diante uma falha precisa aparecer.
async fn run(app: &AppHandle, manual: &mut bool) -> Result<(), Box<dyn Error>> {
    let Some(update) = find(app).await? else {
        if *manual {
            let version = &app.package_info().version;
            inform(app, MessageDialogKind::Info, &format!("Você já tem a versão mais recente ({version})."));
        }
        return Ok(());
    };
    // Janela aberta: ela mostra o aviso, com o mesmo botão de atualizar.
    if app.get_webview_window("main").is_some() {
        let _ = app.emit("update-available", UpdateView::of(&update));
        return Ok(());
    }

    let control = app.state::<Control>();
    let warning = if control.is_recording() {
        "\n\nA gravação está ligada: salve o clipe antes, se quiser guardar os últimos segundos. Ela volta \
         depois de atualizar."
    } else {
        ""
    };
    let notes = plain_notes(update.body.as_deref().unwrap_or_default());
    let accepted = app
        .dialog()
        .message(format!(
            "OCS Clips {} está disponível (você tem a {}).\n\n{notes}{warning}",
            update.version, update.current_version
        ))
        .title("Atualização disponível")
        .buttons(MessageDialogButtons::OkCancelCustom("Atualizar e reiniciar".into(), "Depois".into()))
        .blocking_show();
    if !accepted {
        return Ok(());
    }

    *manual = true;
    let installer = update.download(|_, _| {}, || {}).await?;
    // `install` encerra o processo na hora: a gravação para antes, com ordem, e termina de salvar.
    control.suspend();
    update.install(installer).inspect_err(|_| control.resume())?;
    Ok(())
}

async fn find(app: &AppHandle) -> Result<Option<Update>, tauri_plugin_updater::Error> {
    let found = app.updater()?.check().await?;
    if let Some(update) = &found {
        log::info(&format!("[app] atualização disponível: {}", update.version));
    }
    pending().clone_from(&found);
    Ok(found)
}

/// Versão nova já achada, para a janela que acabou de abrir.
#[tauri::command]
pub fn update_pending() -> Option<UpdateView> {
    pending().as_ref().map(UpdateView::of)
}

/// Botão da janela: procura agora. `null` = já está na mais recente.
#[tauri::command]
pub async fn update_check(app: AppHandle) -> Result<Option<UpdateView>, String> {
    if cfg!(debug_assertions) {
        return Ok(None);
    }
    let found = find(&app).await.map_err(|e| {
        log::error(&format!("[app] atualização: {e}"));
        "Não foi possível procurar atualizações. Confira a internet e tente de novo.".to_owned()
    })?;
    Ok(found.as_ref().map(UpdateView::of))
}

/// Baixa com progresso (`update-progress`, de 0 a 100), para a gravação e instala. O app fecha e o
/// instalador abre a versão nova.
#[tauri::command]
pub async fn update_install(app: AppHandle) -> Result<(), String> {
    let update = pending().clone().ok_or("Nenhuma atualização para instalar.")?;
    let (mut received, mut shown) = (0u64, 0u64);
    let progress = |chunk: usize, total: Option<u64>| {
        received += chunk as u64;
        let percent = total.filter(|t| *t > 0).map_or(0, |t| (received * 100 / t).min(100));
        if percent != shown {
            shown = percent;
            let _ = app.emit("update-progress", percent);
        }
    };
    let installer = update.download(progress, || {}).await.map_err(|e| {
        log::error(&format!("[app] atualização: {e}"));
        "O download falhou. Confira a internet e tente de novo.".to_owned()
    })?;
    // `install` encerra o processo na hora: a gravação para antes, com ordem, e termina de salvar.
    let handle = app.clone();
    let _ = tauri::async_runtime::spawn_blocking(move || handle.state::<Control>().suspend()).await;
    update.install(installer).map_err(|e| {
        app.state::<Control>().resume();
        log::error(&format!("[app] atualização: {e}"));
        "A atualização não pôde ser instalada.".to_owned()
    })
}

fn inform(app: &AppHandle, kind: MessageDialogKind, text: &str) {
    app.dialog().message(text).title("OCS Clips").kind(kind).blocking_show();
}

/// O diálogo é texto puro: o markdown do CHANGELOG vira algo legível.
fn plain_notes(markdown: &str) -> String {
    let lines = markdown.trim().lines().map(|line| {
        let line = line.trim_end().replace("**", "").replace('`', "");
        if line.starts_with('#') {
            format!("{}:", line.trim_start_matches('#').trim())
        } else if let Some(item) = line.strip_prefix("- ") {
            format!("• {item}")
        } else {
            line
        }
    });
    let text = lines.collect::<Vec<_>>().join("\n");
    match text.char_indices().nth(MAX_NOTES_CHARS) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}
