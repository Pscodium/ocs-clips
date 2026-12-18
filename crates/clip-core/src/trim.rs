//! Corte sem recodificar: copia os pacotes e manda o player pular do keyframe até o início escolhido.
//!
//! Áudio e vídeo levam o mesmo trecho extra do começo. Player que ignore o edit list mostra até 2 s a mais,
//! mas nunca dessincroniza.
//!
//! Editar um clipe troca o arquivo dele pelo corte e guarda o original em `.originais/`, escondida na
//! pasta. O corte leva no índice o nome do original e o trecho: abrir de novo no editor mostra o original
//! inteiro com o trecho marcado, e dá para refazer ou desfazer o corte.

use std::{
    fs::{self, File},
    io::{self, BufReader, BufWriter, Read, Seek, SeekFrom},
    os::windows::fs::FileTimesExt,
    path::{Path, PathBuf},
    time::Duration,
};

use capture_sys::AudioTrack;

use crate::{
    library,
    mp4::Mp4Writer,
    reader::{self, Clip, ReadError, Sample},
    save::{self, WRITE_BUFFER},
};

/// Menos que isso nem todo player mostra.
pub const MIN_LENGTH: Duration = Duration::from_millis(200);
/// Pasta dos originais dos clipes editados, dentro da pasta dos clipes.
pub const ORIGINALS: &str = ".originais";
/// Diferença que conta como "o clipe inteiro".
const WHOLE: Duration = Duration::from_millis(50);
const NOTE_VERSION: u8 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioChoice {
    All,
    Apps,
    Mic,
    None,
}

impl AudioChoice {
    const ALL: [Self; 4] = [Self::All, Self::Apps, Self::Mic, Self::None];

    /// Faixas a copiar e o que cada uma vira. Uma fonte só passa a ser o som do clipe.
    fn pick(self, clip: &Clip) -> Vec<(AudioTrack, &[Sample])> {
        let only = |kind| {
            let track = clip.audio.iter().find(|a| a.kind == kind);
            track.map(|a| (AudioTrack::Mix, a.samples.as_slice())).into_iter().collect()
        };
        match self {
            AudioChoice::All => clip.audio.iter().map(|a| (a.kind, a.samples.as_slice())).collect(),
            AudioChoice::Apps => only(AudioTrack::Apps),
            AudioChoice::Mic => only(AudioTrack::Mic),
            AudioChoice::None => Vec::new(),
        }
    }
}

/// Um clipe editado: que trecho do original ele mostra, e com que som.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    /// Nome do arquivo em `.originais/`.
    pub original: String,
    pub start: Duration,
    pub end: Duration,
    pub audio: AudioChoice,
}

impl Edit {
    /// Versão, som, início e fim em µs, nome em UTF-8.
    fn encode(&self) -> Vec<u8> {
        let mut note = vec![NOTE_VERSION, self.audio as u8];
        note.extend((self.start.as_micros() as u64).to_be_bytes());
        note.extend((self.end.as_micros() as u64).to_be_bytes());
        note.extend(self.original.as_bytes());
        note
    }

    fn decode(note: &[u8]) -> Option<Self> {
        let (&[NOTE_VERSION, audio], rest) = note.split_first_chunk::<2>()? else { return None };
        let (start, rest) = rest.split_first_chunk::<8>()?;
        let (end, name) = rest.split_first_chunk::<8>()?;
        Some(Self {
            original: String::from_utf8(name.to_vec()).ok().filter(|n| !n.is_empty())?,
            start: Duration::from_micros(u64::from_be_bytes(*start)),
            end: Duration::from_micros(u64::from_be_bytes(*end)),
            audio: *AudioChoice::ALL.get(usize::from(audio))?,
        })
    }
}

pub fn originals(folder: &Path) -> PathBuf {
    folder.join(ORIGINALS)
}

/// A edição de `clip`, se ele for um corte e o original ainda existir.
pub fn edit_of(folder: &Path, clip: &Clip) -> Option<(Edit, PathBuf)> {
    let edit = Edit::decode(clip.note.as_deref()?)?;
    let original = library::resolve(&originals(folder), &edit.original).filter(|p| p.is_file())?;
    Some((edit, original))
}

/// O clipe e, se ele for um corte, o original guardado. Para a lixeira levar os dois.
pub fn files_of(folder: &Path, path: &Path) -> Vec<PathBuf> {
    let original = reader::read(path).ok().and_then(|clip| edit_of(folder, &clip)).map(|(_, original)| original);
    [path.to_path_buf()].into_iter().chain(original).collect()
}

/// Salva `start..end` de `source` como clipe novo em `folder`. O original não é tocado.
pub fn trim(
    source: &Path,
    folder: &Path,
    name: &str,
    start: Duration,
    end: Duration,
    audio: AudioChoice,
) -> Result<PathBuf, ReadError> {
    let clip = reader::read(source)?;
    let (path, ()) = save::create(folder, name, |file| write(clip, source, file, start, end, audio, None))?;
    Ok(path)
}

/// Troca o clipe `name` pelo trecho `start..end` do original. Na primeira vez, o arquivo atual vira o
/// original. O trecho inteiro com todo o som desfaz a edição.
pub fn edit(folder: &Path, name: &str, start: Duration, end: Duration, audio: AudioChoice) -> Result<(), ReadError> {
    let path = library::resolve(folder, name).filter(|p| p.is_file()).ok_or(ReadError::Unsupported("clipe sumiu"))?;
    let clip = reader::read(&path)?;
    let (previous, source, clip) = match edit_of(folder, &clip) {
        Some((edit, original)) => (Some(edit), original.clone(), reader::read(&original)?),
        None => (None, path.clone(), clip),
    };
    let length = Duration::from_micros(clip.duration_us.max(0) as u64);
    let end = end.min(length);
    if start <= WHOLE && end + WHOLE >= length && audio == AudioChoice::All {
        if previous.is_some() {
            fs::rename(&source, &path)?;
        }
        return Ok(());
    }

    let original = match &previous {
        Some(edit) => edit.original.clone(),
        None => free_name(&originals(folder), name)?,
    };
    let note = Edit { original: original.clone(), start, end, audio }.encode();
    let part = folder.join(format!("{name}.edit.part"));
    // O corte nasce com a data do clipe, que ordena a biblioteca: não muda de lugar na lista. A de
    // modificação fica a de agora, e assim as miniaturas em cache se renovam.
    let created = fs::metadata(&path)?.created()?;
    let written = File::create(&part)
        .map_err(ReadError::from)
        .and_then(|file| write(clip, &source, file, start, end, audio, Some(note)))
        .and_then(|()| {
            let times = fs::FileTimes::new().set_created(created);
            Ok(File::options().write(true).open(&part)?.set_times(times)?)
        });
    let replaced = written.and_then(|()| {
        if previous.is_none() {
            let originals = originals(folder);
            fs::create_dir_all(&originals)?;
            capture_sys::hide(&originals);
            fs::rename(&path, originals.join(&original))?;
        }
        fs::rename(&part, &path).map_err(|e| {
            // Sem o corte no lugar, o original volta: o clipe nunca some.
            if previous.is_none() {
                let _ = fs::rename(originals(folder).join(&original), &path);
            }
            e.into()
        })
    });
    if replaced.is_err() {
        let _ = fs::remove_file(&part);
    }
    replaced
}

/// `name` ou `name (2)`, `name (3)`… que ainda não exista em `folder`.
fn free_name(folder: &Path, name: &str) -> io::Result<String> {
    let stem = Path::new(name).file_stem().unwrap_or_default().to_string_lossy();
    for number in 1.. {
        let candidate = if number == 1 { format!("{stem}.mp4") } else { format!("{stem} ({number}).mp4") };
        if !folder.join(&candidate).exists() {
            return Ok(candidate);
        }
    }
    unreachable!()
}

fn write(
    mut clip: Clip,
    source: &Path,
    file: File,
    start: Duration,
    end: Duration,
    audio: AudioChoice,
    note: Option<Vec<u8>>,
) -> Result<(), ReadError> {
    let (start_us, end_us) = (start.as_micros() as i64, (end.as_micros() as i64).min(clip.duration_us));
    if end_us - start_us < MIN_LENGTH.as_micros() as i64 {
        return Err(ReadError::Unsupported("corte curto demais"));
    }
    let before_start = clip.video.partition_point(|s| s.pts_us <= start_us);
    let first = clip.video[..before_start].iter().rposition(|s| s.keyframe).unwrap_or(0);
    let first_us = clip.video[first].pts_us.min(start_us);

    let mut packets: Vec<(Option<AudioTrack>, Sample)> = Vec::new();
    for (kind, samples) in audio.pick(&clip) {
        // Começa no pacote que já tocava no keyframe.
        let from = samples.partition_point(|s| s.pts_us <= first_us).saturating_sub(1);
        packets.extend(samples[from..].iter().take_while(|s| s.pts_us < end_us).map(|s| (Some(kind), *s)));
    }
    packets.extend(clip.video[first..].iter().take_while(|s| s.pts_us < end_us).map(|s| (None, *s)));
    packets.sort_by_key(|(_, sample)| sample.pts_us);

    let mut input = Input { file: BufReader::with_capacity(WRITE_BUFFER, File::open(source)?), position: 0 };
    let format = std::mem::replace(&mut clip.format, crate::mp4::VideoFormat { width: 0, height: 0, avcc: Vec::new() });
    let mut writer = Mp4Writer::new(BufWriter::with_capacity(WRITE_BUFFER, file), format, start_us)?;
    if let Some(note) = note {
        writer.note(note);
    }
    let mut data = Vec::new();
    for (kind, sample) in packets {
        input.read(&sample, &mut data)?;
        match kind {
            Some(track) => writer.audio(track, &data, sample.pts_us)?,
            None => writer.video(&data, sample.pts_us, sample.keyframe)?,
        }
    }
    let file = writer.finish(end_us)?.into_inner().map_err(io::IntoInnerError::into_error)?;
    // O corte só substitui o clipe depois de estar inteiro no disco.
    file.sync_all()?;
    Ok(())
}

struct Input {
    file: BufReader<File>,
    position: u64,
}

impl Input {
    fn read(&mut self, sample: &Sample, data: &mut Vec<u8>) -> io::Result<()> {
        // Andar dentro do buffer não relê o disco; as faixas ficam a poucos KB uma da outra.
        match i64::try_from(sample.offset).ok().zip(i64::try_from(self.position).ok()) {
            Some((to, from)) => self.file.seek_relative(to - from)?,
            None => {
                self.file.seek(SeekFrom::Start(sample.offset))?;
            }
        }
        data.clear();
        let read = (&mut self.file).take(sample.size.into()).read_to_end(data)?;
        if read != sample.size as usize {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.position = sample.offset + u64::from(sample.size);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mp4::VideoFormat;

    /// Grava, lê, corta no meio de um grupo de quadros e confere o que o player mostraria.
    #[test]
    fn cut_starts_exactly_where_asked() {
        const FRAME_US: i64 = 20_000;
        let folder = std::env::temp_dir().join(format!("ocs-clips-trim-{}", std::process::id()));
        let format = VideoFormat { width: 64, height: 32, avcc: vec![1, 2, 3] };
        let (source, ()) = save::create(&folder, "original", |file| {
            let mut writer = Mp4Writer::new(file, format, 5000)?;
            // Keyframe a cada 10 quadros; o conteúdo de cada amostra é o número dela.
            for i in 0..100u8 {
                let pts_us = 5000 + i64::from(i) * FRAME_US;
                writer.video(&[i, 0], pts_us, i % 10 == 0)?;
                for half in 0..2 {
                    for track in AudioTrack::ALL {
                        writer.audio(track, &[i, track as u8], pts_us + half * 10_000)?;
                    }
                }
            }
            writer.finish(5000 + 100 * FRAME_US).map(|_| ())
        })
        .unwrap();
        let original = reader::read(&source).unwrap();
        assert_eq!((original.duration_us, original.video.len(), original.audio.len()), (2_000_000, 100, 3));
        assert_eq!((original.video[0].pts_us, original.audio[0].samples[0].pts_us), (0, 0));

        // Pede 500 ms..1 s: começa no quadro 25, que depende do keyframe 20.
        let (from, to) = (Duration::from_millis(500), Duration::from_secs(1));
        let path = trim(&source, &folder, "corte", from, to, AudioChoice::Mic).unwrap();
        let cut = reader::read(&path).unwrap();
        assert_eq!((cut.duration_us, cut.video.len(), cut.format.avcc.len()), (500_000, 30, 3));
        assert_eq!((cut.video[0].pts_us, cut.video[5].pts_us), (-100_000, 0));
        assert!(cut.video[0].keyframe && cut.video[10].keyframe && !cut.video[1].keyframe);
        assert_eq!((cut.audio.len(), cut.audio[0].kind), (1, AudioTrack::Mix));
        assert_eq!(cut.audio[0].samples[0].pts_us, -100_000);
        let file = std::fs::read(&path).unwrap();
        assert_eq!(file[cut.audio[0].samples[10].offset as usize..][..2], [25, AudioTrack::Mic as u8]);

        // Editar troca o arquivo e guarda o original; editar de novo parte do original; o inteiro desfaz.
        let name = "original.mp4";
        edit(&folder, name, from, to, AudioChoice::Apps).unwrap();
        let edited = reader::read(&source).unwrap();
        let (found, kept) = edit_of(&folder, &edited).unwrap();
        assert_eq!(found, Edit { original: name.into(), start: from, end: to, audio: AudioChoice::Apps });
        assert_eq!((edited.duration_us, reader::read(&kept).unwrap().duration_us), (500_000, 2_000_000));
        edit(&folder, name, Duration::ZERO, Duration::from_secs(1), AudioChoice::All).unwrap();
        assert_eq!(reader::read(&source).unwrap().duration_us, 1_000_000);
        edit(&folder, name, Duration::ZERO, Duration::from_secs(9), AudioChoice::All).unwrap();
        assert!(reader::read(&source).unwrap().note.is_none() && !kept.exists());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
