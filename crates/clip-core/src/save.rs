//! Transforma um trecho do buffer em `.mp4`. Roda em thread própria, com a gravação andando.

use std::{
    fs::{self, File},
    io::{self, BufWriter},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use crate::{
    mp4::{Mp4Writer, VideoFormat},
    ring::RingReader,
    timeline::Snapshot,
};

pub(crate) const WRITE_BUFFER: usize = 1 << 20;
const MAX_NAME_CHARS: usize = 120;

#[derive(Debug)]
pub enum SaveError {
    /// Ainda não há vídeo no buffer.
    Empty,
    /// O disco não acompanhou: o buffer deu a volta durante a leitura.
    Overwritten,
    NotRecording,
    Io(io::Error),
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SaveError::Empty => f.write_str("ainda não há vídeo no buffer"),
            SaveError::Overwritten => f.write_str("o disco não acompanhou a gravação"),
            SaveError::NotRecording => f.write_str("a gravação não está ativa"),
            SaveError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for SaveError {}

impl From<io::Error> for SaveError {
    fn from(e: io::Error) -> Self {
        SaveError::Io(e)
    }
}

#[derive(Clone, Debug)]
pub struct SavedClip {
    pub path: PathBuf,
    pub duration: Duration,
    pub size: u64,
    /// Leitura e escrita, sem contar a espera pelos últimos quadros.
    pub took: Duration,
}

pub fn save(
    snapshot: &Snapshot,
    ring: &RingReader,
    format: VideoFormat,
    folder: &Path,
    name: &str,
) -> Result<SavedClip, SaveError> {
    let started = Instant::now();
    let (path, size) = create(folder, name, |file| write(snapshot, ring, format, file))?;
    let duration = Duration::from_micros((snapshot.end_us - snapshot.start_us) as u64);
    Ok(SavedClip { path, duration, size, took: started.elapsed() })
}

/// Escreve num `.part` com nome livre e só então renomeia. Falhou, não sobra nada.
pub(crate) fn create<T, E: From<io::Error>>(
    folder: &Path,
    name: &str,
    write: impl FnOnce(File) -> Result<T, E>,
) -> Result<(PathBuf, T), E> {
    fs::create_dir_all(folder)?;
    let (path, part, file) = reserve(folder, &clean_name(name))?;
    let result = write(file).and_then(|value| {
        fs::rename(&part, &path)?;
        Ok(value)
    });
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result.map(|value| (path, value))
}

fn write(snapshot: &Snapshot, ring: &RingReader, format: VideoFormat, file: File) -> Result<u64, SaveError> {
    let out = BufWriter::with_capacity(WRITE_BUFFER, file);
    let mut writer = Mp4Writer::new(out, format, snapshot.start_us)?;
    let mut audio = snapshot.audio.iter().peekable();
    let mut frame = Vec::new();
    for sample in &snapshot.video {
        while let Some(packet) = audio.next_if(|a| a.pts_us <= sample.pts_us) {
            writer.audio(packet.track, &packet.data, packet.pts_us)?;
        }
        if !ring.read(sample.span, &mut frame)? {
            return Err(SaveError::Overwritten);
        }
        writer.video(&frame, sample.pts_us, sample.keyframe)?;
    }
    for packet in audio {
        writer.audio(packet.track, &packet.data, packet.pts_us)?;
    }
    let file = writer.finish(snapshot.end_us)?.into_inner().map_err(io::IntoInnerError::into_error)?;
    Ok(file.metadata()?.len())
}

/// Acha um nome livre e já cria o `.part`, para dois salvamentos seguidos não escolherem o mesmo.
fn reserve(folder: &Path, name: &str) -> io::Result<(PathBuf, PathBuf, File)> {
    let mut number = 1;
    loop {
        let name = if number == 1 { name.to_owned() } else { format!("{name} ({number})") };
        let (path, part) = (folder.join(format!("{name}.mp4")), folder.join(format!("{name}.mp4.part")));
        if !path.exists() {
            match File::create_new(&part) {
                Ok(file) => return Ok((path, part, file)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e),
            }
        }
        number += 1;
    }
}

/// `<programa em primeiro plano> - AAAA-MM-DD HH-MM-SS`. Chamar no instante do atalho.
pub fn clip_name() -> String {
    let app = capture_sys::foreground_app_name().unwrap_or_else(|| "Clipe".into());
    let t = capture_sys::local_time();
    format!("{app} - {:04}-{:02}-{:02} {:02}-{:02}-{:02}", t.year, t.month, t.day, t.hour, t.minute, t.second)
}

/// Tira o que o Windows não aceita em nome de arquivo.
pub fn clean_name(name: &str) -> String {
    let allowed = |c: &char| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c);
    let name: String = name.chars().filter(allowed).take(MAX_NAME_CHARS).collect();
    let name = name.trim().trim_end_matches(['.', ' ']);
    if name.is_empty() { "Clipe" } else { name }.to_owned()
}
