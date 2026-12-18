//! `settings.json` em `app_config_dir`. Lido uma vez no início; escrito só quando muda.

use std::{
    fs, io,
    ops::RangeInclusive,
    path::{Path, PathBuf},
    time::Duration,
};

use clip_core::{
    capture::{AudioConfig, Source},
    profile,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager};

use super::{hotkeys, log};

pub const FILE_NAME: &str = "settings.json";
/// Subir quando um valor já gravado precisar de migração.
const SCHEMA: u32 = 1;
const DURATIONS_SEC: [u32; 3] = [15, 30, 60];
const FPS: [u32; 2] = [30, 60];
const DENOISE_DB: RangeInclusive<i32> = 6..=60;
const GATE_DB: RangeInclusive<i32> = -70..=-20;
const GAIN_DB: RangeInclusive<i32> = -20..=20;
/// Programas que tocam de volta o som já processado. O dos outros programas é capturado na origem, então
/// deles só sobraria o retorno do microfone, que sairia dobrado.
const MIC_RETURN_APPS: [&str; 6] = [
    "NVIDIA Broadcast.exe",
    "NVIDIA RTX Voice.exe",
    "voicemeeter.exe",
    "voicemeeterpro.exe",
    "voicemeeter8.exe",
    "voicemeeter8x64.exe",
];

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
    /// `null` = o principal do Windows.
    pub monitor: Option<String>,
    pub system_audio: bool,
    /// Executáveis fora do clipe.
    pub muted_apps: Vec<String>,
    pub mic: bool,
    /// Som do microfone tocado de volta por programas como o NVIDIA Broadcast.
    pub mic_return: bool,
    pub mic_gain_db: i32,
    pub mic_denoise: bool,
    pub mic_denoise_db: i32,
    pub mic_gate: bool,
    pub mic_gate_db: i32,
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
    /// Aviso no canto da tela ao salvar um clipe (ou falhar).
    pub save_popup: bool,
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
                monitor: None,
                system_audio: true,
                muted_apps: Vec::new(),
                mic: true,
                mic_return: false,
                mic_gain_db: 0,
                mic_denoise: true,
                mic_denoise_db: 40,
                mic_gate: false,
                mic_gate_db: -50,
            },
            output: Output { folder: None },
            app: App { run_in_background: None, autostart: false, save_popup: true },
        }
    }
}

impl Recording {
    pub fn duration(&self) -> Duration {
        Duration::from_secs(self.duration_sec.into())
    }

    pub fn audio(&self) -> AudioConfig {
        let returns = MIC_RETURN_APPS.iter().filter(|_| !self.mic_return).map(|exe| (*exe).to_owned());
        AudioConfig {
            system: self.system_audio,
            mic: self.mic,
            mic_denoise: self.mic_denoise,
            denoise_db: self.mic_denoise_db as f32,
            gate_db: self.mic_gate.then_some(self.mic_gate_db as f32),
            gain_db: self.mic_gain_db as f32,
            excluded: self.muted_apps.iter().cloned().chain(returns).collect(),
        }
    }

    pub fn source(&self) -> Source {
        self.monitor.clone().map_or(Source::PrimaryMonitor, Source::Display)
    }

    pub fn quality(&self) -> profile::Quality {
        match self.quality {
            Quality::High => profile::Quality::High,
            Quality::Max => profile::Quality::Max,
        }
    }
}

pub fn is_mic_return(exe: &str) -> bool {
    MIC_RETURN_APPS.iter().any(|known| known.eq_ignore_ascii_case(exe))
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
            && DENOISE_DB.contains(&self.recording.mic_denoise_db)
            && GATE_DB.contains(&self.recording.mic_gate_db)
            && GAIN_DB.contains(&self.recording.mic_gain_db)
            && self.recording.muted_apps.iter().all(|exe| !exe.is_empty() && !exe.contains(char::is_control))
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
