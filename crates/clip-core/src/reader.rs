//! Leitor de MP4 (ADR 0004): só o que o app e o ocs-screen gravam, H.264 sem B-frames com Opus.

use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
    time::Duration,
};

use capture_sys::AudioTrack;

use crate::mp4::{track_name, VideoFormat, AUDIO_TIMESCALE, NOTE_BOX, OPUS_PRE_SKIP, SECOND_US};

/// Índice de um clipe de 1 minuto tem ~100 KB. Muito acima disso não é um clipe nosso.
const MAX_INDEX: u64 = 64 << 20;

#[derive(Debug)]
pub enum ReadError {
    Io(io::Error),
    Unsupported(&'static str),
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadError::Io(e) => write!(f, "{e}"),
            ReadError::Unsupported(reason) => write!(f, "arquivo não reconhecido: {reason}"),
        }
    }
}

impl std::error::Error for ReadError {}

impl From<io::Error> for ReadError {
    fn from(e: io::Error) -> Self {
        ReadError::Io(e)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub offset: u64,
    pub size: u32,
    /// Instante no clipe. Negativo = antes do começo visível.
    pub pts_us: i64,
    pub keyframe: bool,
}

pub struct Audio {
    pub kind: AudioTrack,
    pub samples: Vec<Sample>,
    /// Onde a caixa `trak` começa no arquivo.
    pub trak_offset: u64,
}

pub struct Clip {
    pub format: VideoFormat,
    pub duration_us: i64,
    pub video: Vec<Sample>,
    pub audio: Vec<Audio>,
    /// O que `Mp4Writer::note` gravou.
    pub note: Option<Vec<u8>>,
}

/// Só a duração, sem ler o índice inteiro.
pub fn duration(path: &Path) -> Result<Duration, ReadError> {
    let mut file = File::open(path)?;
    let (_, size) = find_moov(&mut file)?;
    let mut start = Vec::new();
    file.take(size.min(256)).read_to_end(&mut start)?;
    let (_, duration_us) = movie_header(&start).ok_or(ReadError::Unsupported("sem duração"))?;
    Ok(Duration::from_micros(duration_us.max(0) as u64))
}

pub fn read(path: &Path) -> Result<Clip, ReadError> {
    let mut file = File::open(path)?;
    let (offset, size) = find_moov(&mut file)?;
    if size > MAX_INDEX {
        return Err(ReadError::Unsupported("índice grande demais"));
    }
    let mut moov = Vec::new();
    file.take(size).read_to_end(&mut moov)?;
    let (movie_timescale, duration_us) = movie_header(&moov).ok_or(ReadError::Unsupported("sem duração"))?;

    let mut video = None;
    let mut audio = Vec::new();
    for trak in boxes(&moov).filter(|b| b.kind == *b"trak") {
        let Some(track) = parse_track(trak.body, movie_timescale) else {
            return Err(ReadError::Unsupported("índice inválido"));
        };
        match track {
            Parsed::Video(format, samples) if video.is_none() => video = Some((format, samples)),
            Parsed::Audio(kind, samples) => {
                audio.push(Audio { kind, samples, trak_offset: offset + trak.start as u64 })
            }
            Parsed::Video(..) | Parsed::Other => {}
        }
    }
    let (format, video) = video.ok_or(ReadError::Unsupported("sem vídeo H.264"))?;
    if video.is_empty() {
        return Err(ReadError::Unsupported("vídeo vazio"));
    }
    let note = child(&moov, b"udta").and_then(|udta| child(udta, &NOTE_BOX)).map(<[u8]>::to_vec);
    Ok(Clip { format, duration_us, video, audio, note })
}

/// Posição e tamanho do conteúdo do `moov`; o arquivo fica parado no começo dele.
fn find_moov(file: &mut File) -> Result<(u64, u64), ReadError> {
    let end = file.metadata()?.len();
    let mut position = 0;
    while position + 8 <= end {
        file.seek(SeekFrom::Start(position))?;
        let mut header = [0; 16];
        file.read_exact(&mut header[..8])?;
        let mut header_size = 8;
        let mut size = u64::from(u32::from_be_bytes([header[0], header[1], header[2], header[3]]));
        if size == 1 {
            file.read_exact(&mut header[8..])?;
            size = be(&header[8..]);
            header_size = 16;
        } else if size == 0 {
            size = end - position;
        }
        if size < header_size || size > end - position {
            break;
        }
        if &header[4..8] == b"moov" {
            return Ok((position + header_size, size - header_size));
        }
        position += size;
    }
    Err(ReadError::Unsupported("não é um MP4 completo"))
}

enum Parsed {
    Video(VideoFormat, Vec<Sample>),
    Audio(AudioTrack, Vec<Sample>),
    Other,
}

fn parse_track(trak: &[u8], movie_timescale: i64) -> Option<Parsed> {
    let mdia = child(trak, b"mdia")?;
    let (timescale, _) = header_times(child(mdia, b"mdhd")?)?;
    let handler = child(mdia, b"hdlr")?;
    let stbl = child(child(mdia, b"minf")?, b"stbl")?;
    let entry = boxes(child(stbl, b"stsd")?.get(8..)?).next()?;

    let edits = child(trak, b"edts").and_then(|edts| child(edts, b"elst"));
    let (empty, media_time) = edits.and_then(edit_list).unwrap_or((0, None));
    let empty_us = empty * SECOND_US / movie_timescale;
    let at = |first: i64| move |tick: i64| (tick - first) * SECOND_US / timescale + empty_us;

    match (handler.get(8..12)?, &entry.kind) {
        (b"vide", b"avc1") => {
            if child(stbl, b"ctts").is_some() {
                return None; // B-frames: nem o app nem o ocs-screen geram
            }
            let size = |at: usize| Some(be(entry.body.get(at..at + 2)?) as u32);
            let avcc = child(entry.body.get(78..)?, b"avcC")?.to_vec();
            let format = VideoFormat { width: size(24)?, height: size(26)?, avcc };
            Some(Parsed::Video(format, samples(stbl, at(media_time.unwrap_or(0)))?))
        }
        (b"soun", b"Opus") => {
            let name = handler.get(24..)?.split(|b| *b == 0).next()?;
            let kind = AudioTrack::ALL.into_iter().find(|k| track_name(*k).as_bytes() == name);
            // O player descarta o atraso do encoder; o instante do pacote é o do som que ele traz.
            let pre_skip = OPUS_PRE_SKIP * timescale / AUDIO_TIMESCALE;
            let samples = samples(stbl, at(media_time.unwrap_or(pre_skip) - pre_skip))?;
            Some(Parsed::Audio(kind.unwrap_or(AudioTrack::Mix), samples))
        }
        _ => Some(Parsed::Other),
    }
}

/// Espaço vazio antes da mídia (no tempo do filme) e onde ela começa a tocar.
fn edit_list(elst: &[u8]) -> Option<(i64, Option<i64>)> {
    let long = *elst.first()? == 1;
    let width = if long { 20 } else { 12 };
    let mut empty = 0;
    for entry in elst.get(8..)?.chunks_exact(width) {
        let (duration, start) = if long {
            (be(&entry[..8]) as i64, be(&entry[8..16]) as i64)
        } else {
            (be(&entry[..4]) as i64, i64::from(be(&entry[4..8]) as u32 as i32))
        };
        if start >= 0 {
            return Some((empty, Some(start)));
        }
        empty += duration;
    }
    Some((empty, None))
}

fn samples(stbl: &[u8], instant: impl Fn(i64) -> i64) -> Option<Vec<Sample>> {
    let sizes = child(stbl, b"stsz")?;
    let (fixed, count) = (word(sizes, 1)?, word(sizes, 2)? as usize);
    if fixed == 0 && sizes.len() < 12 + count * 4 {
        return None;
    }
    let keyframes: Option<Vec<u32>> = child(stbl, b"stss")
        .map(|b| b.get(8..).unwrap_or_default().as_chunks::<4>().0.iter().map(|c| be(c) as u32).collect());

    let durations = child(stbl, b"stts")?.get(8..)?.as_chunks::<8>().0.iter();
    let mut durations = durations.flat_map(|run| std::iter::repeat_n(be(&run[4..]) as i64, be(&run[..4]) as usize));

    let chunks: Vec<u64> = match child(stbl, b"stco") {
        Some(stco) => stco.get(8..)?.as_chunks::<4>().0.iter().map(|c| be(c)).collect(),
        None => child(stbl, b"co64")?.get(8..)?.as_chunks::<8>().0.iter().map(|c| be(c)).collect(),
    };
    let runs: Vec<(usize, u32)> = child(stbl, b"stsc")?
        .get(8..)?
        .as_chunks::<12>()
        .0
        .iter()
        .map(|c| (be(&c[..4]) as usize, be(&c[4..8]) as u32))
        .collect();

    let mut out = Vec::with_capacity(count.min(sizes.len()));
    let (mut tick, mut run) = (0, 0);
    for (index, chunk) in chunks.iter().enumerate() {
        while runs.get(run + 1).is_some_and(|(first, _)| *first <= index + 1) {
            run += 1;
        }
        let mut offset = *chunk;
        for _ in 0..runs.get(run)?.1 {
            if out.len() == count {
                break;
            }
            let size = if fixed > 0 { fixed } else { word(sizes, 3 + out.len())? };
            let number = out.len() as u32 + 1;
            let keyframe = keyframes.as_ref().is_none_or(|k| k.binary_search(&number).is_ok());
            out.push(Sample { offset, size, pts_us: instant(tick), keyframe });
            offset += u64::from(size);
            tick += durations.next().unwrap_or(0);
        }
    }
    (out.len() == count).then_some(out)
}

/// Escala de tempo e duração em µs.
fn movie_header(moov: &[u8]) -> Option<(i64, i64)> {
    let (timescale, duration) = header_times(child(moov, b"mvhd")?)?;
    Some((timescale, duration.checked_mul(SECOND_US)? / timescale))
}

/// `mvhd` e `mdhd` começam iguais.
fn header_times(header: &[u8]) -> Option<(i64, i64)> {
    let (timescale, duration) = if *header.first()? == 1 {
        (be(header.get(20..24)?), be(header.get(24..32)?))
    } else {
        (be(header.get(12..16)?), be(header.get(16..20)?))
    };
    (timescale > 0).then_some((timescale as i64, duration as i64))
}

struct Mp4Box<'a> {
    kind: [u8; 4],
    start: usize,
    body: &'a [u8],
}

/// Caixas em sequência; para na primeira que não couber.
fn boxes(data: &[u8]) -> impl Iterator<Item = Mp4Box<'_>> {
    let mut start = 0;
    std::iter::from_fn(move || {
        let size = be(data.get(start..start + 4)?) as usize;
        let kind = data.get(start + 4..start + 8)?.try_into().ok()?;
        let body = data.get(start + 8..start.checked_add(size)?)?;
        let found = Mp4Box { kind, start, body };
        start += size;
        Some(found)
    })
}

fn child<'a>(data: &'a [u8], kind: &[u8; 4]) -> Option<&'a [u8]> {
    boxes(data).find(|b| b.kind == *kind).map(|b| b.body)
}

/// Palavra de 32 bits número `index`.
fn word(data: &[u8], index: usize) -> Option<u32> {
    data.get(index * 4..index * 4 + 4).map(|c| be(c) as u32)
}

fn be(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0, |value, byte| value << 8 | u64::from(*byte))
}
