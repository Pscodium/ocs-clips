//! Atalho global de salvar. Só fica registrado com a gravação ligada, para não tomar a combinação de
//! outro programa à toa.

use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use super::{control::Control, log};

/// Exige modificador, menos nas teclas F: uma letra solta seria roubada de todos os programas.
pub fn parse(text: &str) -> Option<Shortcut> {
    let shortcut: Shortcut = text.parse().ok()?;
    let function_key = text.strip_prefix('F').is_some_and(|n| n.parse::<u8>().is_ok());
    (function_key || !shortcut.mods.is_empty()).then_some(shortcut)
}

/// Troca o atalho registrado. Se o novo falhar, o atual continua valendo.
pub fn replace(app: &AppHandle, current: &mut Option<Shortcut>, wanted: Option<&str>) -> Result<(), String> {
    let new = match wanted {
        Some(text) => Some(parse(text).ok_or_else(|| format!("O atalho {text} não é válido."))?),
        None => None,
    };
    if new == *current {
        return Ok(());
    }
    if let (Some(shortcut), Some(text)) = (new, wanted) {
        let registered = app.global_shortcut().on_shortcut(shortcut, |app, _, event| {
            if event.state == ShortcutState::Pressed {
                app.state::<Control>().save();
            }
        });
        registered.map_err(|e| {
            log::error(&format!("[app] atalho {text}: {e}"));
            format!("O atalho {text} já é usado por outro programa. Escolha outro em Configurações.")
        })?;
    }
    if let Some(old) = std::mem::replace(current, new) {
        let _ = app.global_shortcut().unregister(old);
    }
    Ok(())
}
