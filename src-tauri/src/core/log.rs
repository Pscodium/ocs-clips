//! Log em arquivo. O app não tem console, então é aqui que o nativo e os pânicos aparecem.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};

use clip_core::capture::{self, LogLevel};

/// Cheio, vira `.old`. Teto total: o dobro disso.
const MAX_BYTES: u64 = 1 << 20;

struct Log {
    path: PathBuf,
    file: File,
    written: u64,
}

static LOG: OnceLock<Mutex<Log>> = OnceLock::new();

/// Sem log o app funciona igual, então falha aqui não impede o início.
pub fn init(dir: &Path) {
    let path = dir.join("ocs-clips.log");
    let Ok(log) = fs::create_dir_all(dir).and_then(|()| open(path)) else { return };
    if LOG.set(Mutex::new(log)).is_err() {
        return;
    }
    capture::set_logger(write);
    std::panic::set_hook(Box::new(|panic| error(&format!("[app] pânico: {panic}"))));
}

fn open(path: PathBuf) -> io::Result<Log> {
    let file = OpenOptions::new().create(true).append(true).open(&path)?;
    let written = file.metadata()?.len();
    Ok(Log { path, file, written })
}

pub fn info(text: &str) {
    write(LogLevel::Info, text);
}

pub fn error(text: &str) {
    write(LogLevel::Error, text);
}

fn write(level: LogLevel, text: &str) {
    if level == LogLevel::Debug && !cfg!(debug_assertions) {
        return;
    }
    let Some(log) = LOG.get() else { return };
    let t = capture::local_time();
    let line = format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03} {level:?} {}\n",
        t.year,
        t.month,
        t.day,
        t.hour,
        t.minute,
        t.second,
        t.milliseconds,
        text.trim_end()
    );
    let mut log = log.lock().unwrap_or_else(|e| e.into_inner());
    if log.written > MAX_BYTES {
        let path = log.path.clone();
        let _ = fs::rename(&path, path.with_extension("log.old"));
        if let Ok(new) = open(path) {
            *log = new;
        }
    }
    if log.file.write_all(line.as_bytes()).is_ok() {
        log.written += line.len() as u64;
    }
}
