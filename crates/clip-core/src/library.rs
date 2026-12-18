//! Os clipes da pasta. De fora chega sempre um nome, nunca um caminho: `resolve` garante que ele fica
//! dentro da pasta.

use std::{
    fs, io,
    path::{Component, Path, PathBuf},
    time::{Duration, SystemTime},
};

use crate::{reader, save};

const EXTENSION: &str = "mp4";

pub struct Entry {
    pub name: String,
    pub size: u64,
    /// Quando o clipe foi salvo. Um corte herda a do clipe (`trim::edit`).
    pub created: SystemTime,
    /// Muda a cada corte: renova a miniatura.
    pub modified: SystemTime,
    /// `None` = arquivo que o app não consegue ler.
    pub duration: Option<Duration>,
}

/// Do mais novo para o mais antigo. Pasta que ainda não existe é biblioteca vazia.
pub fn list(folder: &Path) -> io::Result<Vec<Entry>> {
    let files = match fs::read_dir(folder) {
        Ok(files) => files,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut entries: Vec<Entry> = files
        .flatten()
        .filter_map(|file| {
            let name = file.file_name().into_string().ok()?;
            let path = resolve(folder, &name)?;
            let metadata = file.metadata().ok().filter(fs::Metadata::is_file)?;
            let modified = metadata.modified().ok()?;
            let created = metadata.created().unwrap_or(modified);
            Some(Entry { name, size: metadata.len(), created, modified, duration: reader::duration(&path).ok() })
        })
        .collect();
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.created));
    Ok(entries)
}

/// Caminho do clipe, se o nome for mesmo só um nome de `.mp4`.
pub fn resolve(folder: &Path, name: &str) -> Option<PathBuf> {
    let path = Path::new(name);
    let plain = matches!(path.components().collect::<Vec<_>>()[..], [Component::Normal(only)] if only == name);
    let video = path.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION));
    // `:` abriria um fluxo alternativo do NTFS.
    (plain && video && !name.contains(':')).then(|| folder.join(path))
}

/// Devolve o nome novo, já com a extensão.
pub fn rename(folder: &Path, name: &str, new_name: &str) -> io::Result<String> {
    let from = resolve(folder, name).ok_or(io::ErrorKind::InvalidInput)?;
    let new_name = format!("{}.{EXTENSION}", save::clean_name(new_name));
    let to = folder.join(&new_name);
    // Mudar só maiúsculas aponta para o mesmo arquivo, e pode.
    if to.exists() && !name.eq_ignore_ascii_case(&new_name) {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    fs::rename(from, to)?;
    Ok(new_name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_names_resolve() {
        let folder = Path::new(r"C:\clipes");
        assert!(resolve(folder, "jogo (2).MP4").is_some());
        for name in ["", "..", "a.txt", r"..\a.mp4", "x/a.mp4", r"C:\a.mp4", "C:a.mp4", "a.mp4:b.mp4", "./a.mp4"] {
            assert!(resolve(folder, name).is_none(), "{name}");
        }
    }
}
