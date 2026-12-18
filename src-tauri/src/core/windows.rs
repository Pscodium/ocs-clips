//! A janela nasce sob demanda e morre ao fechar: sem janela, sem webview.

use std::time::Instant;

use serde_json::json;
use tauri::{
    webview::PageLoadEvent, window::Color, AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind, MessageDialogResult};

use super::{control::Control, log};
use crate::platform;

const MAIN: &str = "main";
/// `--bg` de `ui/shared/theme.css`: a janela aparece na hora, já com a cor do tema.
const DARK: Color = Color(0x16, 0x17, 0x1a, 0xff);
const LIGHT: Color = Color(0xf5, 0xf5, 0xf7, 0xff);

const KEEP: &str = "Continuar em segundo plano";
const CLOSE: &str = "Encerrar";

pub fn open(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN) {
        let _ = window.unminimize();
        let _ = window.set_focus();
        return;
    }
    let started = Instant::now();
    let built = WebviewWindowBuilder::new(app, MAIN, WebviewUrl::App("index.html".into()))
        .title("OCS Clips")
        .inner_size(1080.0, 720.0)
        .min_inner_size(760.0, 520.0)
        // Barra de título desenhada pela página (`ui/shared/TitleBar.svelte`), com a cor do app. A sombra
        // devolve a borda, o redimensionamento e, no Windows 11, os cantos arredondados.
        .decorations(false)
        .shadow(true)
        .center()
        .background_color(if platform::prefers_dark() { DARK } else { LIGHT })
        .on_page_load(move |_, payload| {
            if payload.event() == PageLoadEvent::Finished {
                log::info(&format!("[app] página carregada em {} ms", started.elapsed().as_millis()));
            }
        })
        .build();
    let window = match built {
        Ok(window) => window,
        Err(e) => return log::error(&format!("[app] janela: {e}")),
    };
    log::info(&format!("[app] janela criada em {} ms", started.elapsed().as_millis()));

    let handle = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            if handle.state::<Control>().settings().app.run_in_background.is_none() {
                api.prevent_close();
                ask_background(handle.clone());
            }
        }
    });
}

/// Primeiro fechamento: pergunta e guarda a resposta (ADR 0005). Cancelar deixa a janela aberta.
fn ask_background(window: WebviewWindow) {
    let dialog = window
        .dialog()
        .message(
            "Fechar a janela pode encerrar o app ou deixá-lo na bandeja, ao lado do relógio, pronto para \
             gravar.\n\nA escolha fica guardada e pode ser mudada em Configurações.",
        )
        .title("Manter o OCS Clips em segundo plano?")
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::YesNoCancelCustom(KEEP.into(), CLOSE.into(), "Cancelar".into()))
        .parent(&window);
    // A resposta chega fora da thread principal, então pode esperar a escolha ser gravada.
    dialog.show_with_result(move |answer| {
        let keep = match answer {
            MessageDialogResult::Yes => true,
            MessageDialogResult::No => false,
            MessageDialogResult::Custom(text) if text == KEEP => true,
            MessageDialogResult::Custom(text) if text == CLOSE => false,
            _ => return,
        };
        if let Err(e) = window.state::<Control>().change(json!({ "app": { "runInBackground": keep } })) {
            log::error(&format!("[app] {e}"));
        }
        let _ = window.destroy();
    });
}
