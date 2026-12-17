//! `settings.json` em `app_config_dir`. Lido uma vez no início; escrito só quando muda.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

use clip_core::{capture::AudioConfig, profile};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager};

use super::{hotkeys, log};

pub const FILE_NAME: &str = "settings.json";
/// Subir quando um valor já gravado precisar de migração.
const SCHEMA: u32 = 1;
const DURATIONS_SEC: [u32; 3] = [15, 30, 60];
const FPS: [u32; 2] = [30, 60];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub schema: u32,
    pub recording: Recording,
    pub output: Output,
    pub app: App,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Recording {
    pub enabled: bool,
    pub shortcut: String,
    pub duration_sec: u32,
    pub quality: Quality,
    pub fps: u32,
    pub system_audio: bool,
    pub mic: bool,
    pub mic_denoise: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    High,
    Max,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Output {
    /// `null` = `Vídeos\OCS Clips`.
    pub folder: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct App {
    /// `null` = perguntar ao fechar a janela pela primeira vez (ADR 0005).
    pub run_in_background: Option<bool>,
    pub autostart: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema: SCHEMA,
            recording: Recording {
                enabled: false,
                shortcut: "Alt+Shift+C".into(),
                duration_sec: 30,
                quality: Quality::High,
                fps: 60,
                system_audio: true,
                mic: true,
                mic_denoise: true,
            },
            output: Output { folder: None },
            app: App { run_in_background: None, autostart: false },
        }
    }
}

impl Recording {
    pub fn duration(&self) -> Duration {
        Duration::from_secs(self.duration_sec.into())
    }

    pub fn audio(&self) -> AudioConfig {
        AudioConfig { system: self.system_audio, mic: self.mic, mic_denoise: self.mic_denoise }
    }

    pub fn quality(&self) -> profile::Quality {
        match self.quality {
            Quality::High => profile::Quality::High,
            Quality::Max => profile::Quality::Max,
        }
    }
}

impl Output {
    pub fn resolve(&self, app: &AppHandle) -> PathBuf {
        self.folder.clone().unwrap_or_else(|| {
            let videos = app.path().video_dir().or_else(|_| app.path().home_dir()).unwrap_or_default();
            videos.join("OCS Clips")
        })
    }
}

impl Settings {
    fn valid(&self) -> bool {
        DURATIONS_SEC.contains(&self.recording.duration_sec)
            && FPS.contains(&self.recording.fps)
            && hotkeys::parse(&self.recording.shortcut).is_some()
            && self.output.folder.as_ref().is_none_or(|f| f.is_absolute())
    }

    /// Aplica `{ seção: { campo: valor } }` campo a campo. O que for inválido fica como está e volta na
    /// lista, sem levar o resto junto.
    pub fn merge(&self, patch: &Value) -> (Self, Vec<String>) {
        let mut current = self.clone();
        let mut rejected = Vec::new();
        for (section, fields) in patch.as_object().into_iter().flatten() {
            for (field, value) in fields.as_object().into_iter().flatten() {
                let mut candidate = serde_json::to_value(&current).unwrap_or_default();
                candidate[section][field] = value.clone();
                match serde_json::from_value::<Self>(candidate) {
                    Ok(next) if next.valid() => current = next,
                    _ => rejected.push(format!("{section}.{field}")),
                }
            }
        }
        (current, rejected)
    }

    pub fn load(path: &Path) -> Self {
        let defaults = Self::default();
        let raw = match fs::read_to_string(path) {
            Ok(raw) => raw,
            Err(e) => {
                if e.kind() != io::ErrorKind::NotFound {
                    log::error(&format!("[app] configurações: {e}"));
                }
                return defaults;
            }
        };
        match serde_json::from_str(&raw) {
            Ok(saved) => {
                let (settings, rejected) = defaults.merge(&saved);
                if !rejected.is_empty() {
                    log::error(&format!("[app] configurações inválidas, usando o padrão: {}", rejected.join(", ")));
                }
                settings
            }
            Err(e) => {
                log::error(&format!("[app] {FILE_NAME} ilegível, guardado como .invalid: {e}"));
                let _ = fs::copy(path, path.with_extension("json.invalid"));
                defaults
            }
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        fs::rename(&tmp, path)
    }
}
