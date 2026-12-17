//! Comandos da janela: validam e repassam.

use std::path::PathBuf;

use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, State};

use crate::core::{
    control::{Control, Status},
    settings::Settings,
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
