//! Atualização pelo GitHub Releases (`latest.json`): uma checagem ~30 s depois de abrir e outra quando o
//! usuário pede na bandeja. Nada periódico, e tudo em diálogo nativo, sem webview.

use std::{
    error::Error,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Duration,
};

use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::UpdaterExt;

use super::{control::Control, log};
use crate::platform;

const STARTUP_DELAY: Duration = Duration::from_secs(30);
const MAX_NOTES_CHARS: usize = 1200;

static CHECKING: AtomicBool = AtomicBool::new(false);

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
    let Some(update) = app.updater()?.check().await? else {
        if *manual {
            let version = &app.package_info().version;
            inform(app, MessageDialogKind::Info, &format!("Você já tem a versão mais recente ({version})."));
        }
        return Ok(());
    };
    log::info(&format!("[app] atualização disponível: {}", update.version));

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
