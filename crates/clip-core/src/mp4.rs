//! Escritor de MP4 (ADR 0004): uma faixa H.264 sem B-frames, uma Opus, `moov` no fim e edit list.

use std::io::{self, Seek, SeekFrom, Write};

const MOVIE_TIMESCALE: i64 = 1000;
const VIDEO_TIMESCALE: i64 = 90_000;
const AUDIO_TIMESCALE: i64 = 48_000;
/// Pacote Opus de 10 ms em 48 kHz.
const OPUS_SAMPLES: i64 = 480;
/// Atraso do encoder Opus, que o player descarta.
const OPUS_PRE_SKIP: i64 = 312;
/// O relógio do áudio oscila alguns ms em relação ao QPC; só acima disso é buraco de verdade.
const AUDIO_GAP_US: i64 = 20_000;
const SECOND_US: i64 = 1_000_000;
/// `ftyp` fixo: 8 de cabeçalho + 8 + 16 de marcas.
const FTYP_SIZE: u64 = 32;

pub struct VideoFormat {
    pub width: u32,
    pub height: u32,
    /// Conteúdo da caixa `avcC`.
    pub avcc: Vec<u8>,
}

#[derive(Default)]
struct Track {
    sizes: Vec<u32>,
    pts_us: Vec<i64>,
    /// (deslocamento no arquivo, amostras no bloco)
    chunks: Vec<(u32, u32)>,
}

/// Amostras entram em ordem de tempo, já intercaladas. Escreve direto no destino: só o índice fica em
/// memória.
pub struct Mp4Writer<W> {
    out: W,
    position: u64,
    format: VideoFormat,
    start_us: i64,
    video: Track,
    keyframes: Vec<u32>,
    audio: Track,
    last_was_video: Option<bool>,
}

impl<W: Write + Seek> Mp4Writer<W> {
    pub fn new(mut out: W, format: VideoFormat, start_us: i64) -> io::Result<Self> {
        let mut header = Vec::new();
        mp4_box(&mut header, b"ftyp", |b| {
            b.extend(b"isom");
            words(b, &[512]);
            b.extend(b"isomiso2avc1mp41");
        });
        // Tamanho do `mdat` fica para o `finish`.
        header.extend([0; 4]);
        header.extend(b"mdat");
        out.write_all(&header)?;
        Ok(Self {
            out,
            position: header.len() as u64,
            format,
            start_us,
            video: Track::default(),
            keyframes: Vec::new(),
            audio: Track::default(),
            last_was_video: None,
        })
    }

    pub fn video(&mut self, data: &[u8], pts_us: i64, keyframe: bool) -> io::Result<()> {
        if keyframe {
            self.keyframes.push(self.video.sizes.len() as u32 + 1);
        }
        self.sample(data, pts_us, true)
    }

    pub fn audio(&mut self, data: &[u8], pts_us: i64) -> io::Result<()> {
        self.sample(data, pts_us, false)
    }

    fn sample(&mut self, data: &[u8], pts_us: i64, is_video: bool) -> io::Result<()> {
        let end = self.position + data.len() as u64;
        if end > u64::from(u32::MAX) {
            return Err(io::Error::new(io::ErrorKind::FileTooLarge, "clipe acima de 4 GB"));
        }
        self.out.write_all(data)?;
        let track = if is_video { &mut self.video } else { &mut self.audio };
        track.sizes.push(data.len() as u32);
        track.pts_us.push(pts_us);
        match track.chunks.last_mut() {
            Some((_, count)) if self.last_was_video == Some(is_video) => *count += 1,
            _ => track.chunks.push((self.position as u32, 1)),
        }
        self.position = end;
        self.last_was_video = Some(is_video);
        Ok(())
    }

    pub fn finish(mut self, end_us: i64) -> io::Result<W> {
        let moov = self.moov(end_us);
        self.out.write_all(&moov)?;
        self.out.seek(SeekFrom::Start(FTYP_SIZE))?;
        self.out.write_all(&((self.position - FTYP_SIZE) as u32).to_be_bytes())?;
        self.out.flush()?;
        Ok(self.out)
    }

    fn moov(&self, end_us: i64) -> Vec<u8> {
        let duration_us = end_us - self.start_us;
        let duration = scale(duration_us, MOVIE_TIMESCALE);
        let mut moov = Vec::new();
        mp4_box(&mut moov, b"moov", |b| {
            full_box(b, b"mvhd", 0, |b| {
                words(b, &[0, 0, MOVIE_TIMESCALE as u32, duration as u32, 0x0001_0000]);
                b.extend([1, 0]); // volume
                b.extend([0; 10]);
                identity_matrix(b);
                b.extend([0; 24]);
                words(b, &[3]); // próximo id de faixa
            });
            self.video_track(b, duration, scale(duration_us, VIDEO_TIMESCALE));
            if !self.audio.sizes.is_empty() {
                self.audio_track(b, duration);
            }
        });
        moov
    }

    fn video_track(&self, b: &mut Vec<u8>, movie_duration: i64, media_duration: i64) {
        let ticks: Vec<i64> = self.video.pts_us.iter().map(|t| scale(t - self.start_us, VIDEO_TIMESCALE)).collect();
        let deltas = deltas(&ticks, media_duration);
        mp4_box(b, b"trak", |b| {
            tkhd(b, 1, movie_duration, 0, self.format.width, self.format.height);
            mp4_box(b, b"edts", |b| elst(b, &[(movie_duration, 0)]));
            mp4_box(b, b"mdia", |b| {
                media_header(b, VIDEO_TIMESCALE, deltas.iter().sum(), b"vide", "Video");
                mp4_box(b, b"minf", |b| {
                    full_box(b, b"vmhd", 1, |b| b.extend([0; 8]));
                    data_information(b);
                    mp4_box(b, b"stbl", |b| {
                        full_box(b, b"stsd", 0, |b| {
                            words(b, &[1]);
                            self.avc1(b);
                        });
                        full_box(b, b"stss", 0, |b| {
                            words(b, &[self.keyframes.len() as u32]);
                            words(b, &self.keyframes);
                        });
                        self.video.tables(b, &deltas);
                    });
                });
            });
        });
    }

    fn audio_track(&self, b: &mut Vec<u8>, movie_duration: i64) {
        let first_us = self.audio.pts_us[0];
        let ticks = audio_ticks(&self.audio.pts_us);
        let end = ticks.last().map_or(0, |last| last + OPUS_SAMPLES);
        let deltas = deltas(&ticks, end);

        // O primeiro pacote começa antes do vídeo (pular o excesso) ou depois (trecho vazio).
        let late = scale((first_us - self.start_us).max(0), MOVIE_TIMESCALE);
        let skip = OPUS_PRE_SKIP + scale((self.start_us - first_us).max(0), AUDIO_TIMESCALE);
        let mut edits = vec![((movie_duration - late).max(0), skip)];
        if late > 0 {
            edits.insert(0, (late, -1));
        }

        mp4_box(b, b"trak", |b| {
            tkhd(b, 2, movie_duration, 0x0100, 0, 0);
            mp4_box(b, b"edts", |b| elst(b, &edits));
            mp4_box(b, b"mdia", |b| {
                media_header(b, AUDIO_TIMESCALE, end, b"soun", "Audio");
                mp4_box(b, b"minf", |b| {
                    full_box(b, b"smhd", 0, |b| b.extend([0; 4]));
                    data_information(b);
                    mp4_box(b, b"stbl", |b| {
                        full_box(b, b"stsd", 0, |b| {
                            words(b, &[1]);
                            opus(b);
                        });
                        self.audio.tables(b, &deltas);
                    });
                });
            });
        });
    }

    fn avc1(&self, b: &mut Vec<u8>) {
        mp4_box(b, b"avc1", |b| {
            b.extend([0, 0, 0, 0, 0, 0, 0, 1]);
            b.extend([0; 16]);
            b.extend((self.format.width as u16).to_be_bytes());
            b.extend((self.format.height as u16).to_be_bytes());
            words(b, &[0x0048_0000, 0x0048_0000, 0]); // 72 dpi
            b.extend([0, 1]);
            b.extend([0; 32]); // nome do codec
            b.extend([0, 24, 0xff, 0xff]);
            mp4_box(b, b"avcC", |b| b.extend(&self.format.avcc));
            // BT.709 limitado, como o encoder escreve no SPS.
            mp4_box(b, b"colr", |b| b.extend(b"nclx\0\x01\0\x01\0\x01\0"));
        });
    }
}

impl Track {
    fn tables(&self, b: &mut Vec<u8>, deltas: &[i64]) {
        full_box(b, b"stts", 0, |b| {
            let runs = runs(deltas.iter().map(|d| *d as u32));
            words(b, &[runs.len() as u32]);
            runs.iter().for_each(|(value, count)| words(b, &[*count, *value]));
        });
        full_box(b, b"stsc", 0, |b| {
            let runs = runs(self.chunks.iter().map(|(_, samples)| *samples));
            words(b, &[runs.len() as u32]);
            let mut chunk = 1;
            for (samples, count) in runs {
                words(b, &[chunk, samples, 1]);
                chunk += count;
            }
        });
        full_box(b, b"stsz", 0, |b| {
            words(b, &[0, self.sizes.len() as u32]);
            words(b, &self.sizes);
        });
        full_box(b, b"stco", 0, |b| {
            words(b, &[self.chunks.len() as u32]);
            self.chunks.iter().for_each(|(offset, _)| words(b, &[*offset]));
        });
    }
}

/// Posição de cada pacote: 10 ms um do outro, exceto onde o áudio parou de verdade.
fn audio_ticks(pts_us: &[i64]) -> Vec<i64> {
    let mut next = 0;
    let ticks = pts_us.iter().map(|pts| {
        let late_us = pts - pts_us[0] - next * SECOND_US / AUDIO_TIMESCALE;
        if late_us > AUDIO_GAP_US {
            next += scale(late_us, AUDIO_TIMESCALE);
        }
        let tick = next;
        next += OPUS_SAMPLES;
        tick
    });
    ticks.collect()
}

fn scale(us: i64, timescale: i64) -> i64 {
    (us * timescale + SECOND_US / 2).div_euclid(SECOND_US)
}

/// Duração de cada amostra. Nunca zero: alguns players descartam o quadro.
fn deltas(ticks: &[i64], end: i64) -> Vec<i64> {
    let next = ticks.iter().skip(1).copied().chain([end]);
    ticks.iter().zip(next).map(|(now, next)| (next - now).max(1)).collect()
}

/// (valor, repetições seguidas)
fn runs(values: impl Iterator<Item = u32>) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = Vec::new();
    for value in values {
        match out.last_mut() {
            Some((last, count)) if *last == value => *count += 1,
            _ => out.push((value, 1)),
        }
    }
    out
}

fn words(b: &mut Vec<u8>, values: &[u32]) {
    values.iter().for_each(|v| b.extend(v.to_be_bytes()));
}

fn mp4_box(b: &mut Vec<u8>, kind: &[u8; 4], body: impl FnOnce(&mut Vec<u8>)) {
    let start = b.len();
    b.extend([0; 4]);
    b.extend(kind);
    body(b);
    let size = (b.len() - start) as u32;
    b[start..start + 4].copy_from_slice(&size.to_be_bytes());
}

/// Caixa com versão (sempre 0 aqui) e flags.
fn full_box(b: &mut Vec<u8>, kind: &[u8; 4], flags: u32, body: impl FnOnce(&mut Vec<u8>)) {
    mp4_box(b, kind, |b| {
        words(b, &[flags]);
        body(b);
    });
}

fn identity_matrix(b: &mut Vec<u8>) {
    words(b, &[0x0001_0000, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000]);
}

fn tkhd(b: &mut Vec<u8>, id: u32, duration: i64, volume: u16, width: u32, height: u32) {
    full_box(b, b"tkhd", 3, |b| {
        words(b, &[0, 0, id, 0, duration as u32, 0, 0, 0]);
        b.extend(volume.to_be_bytes());
        b.extend([0; 2]);
        identity_matrix(b);
        words(b, &[width << 16, height << 16]);
    });
}

/// Trechos (duração no tempo do filme, início na mídia; -1 = vazio).
fn elst(b: &mut Vec<u8>, edits: &[(i64, i64)]) {
    full_box(b, b"elst", 0, |b| {
        words(b, &[edits.len() as u32]);
        for (duration, media_time) in edits {
            words(b, &[*duration as u32, *media_time as i32 as u32, 0x0001_0000]);
        }
    });
}

fn media_header(b: &mut Vec<u8>, timescale: i64, duration: i64, handler: &[u8; 4], name: &str) {
    full_box(b, b"mdhd", 0, |b| {
        words(b, &[0, 0, timescale as u32, duration as u32]);
        b.extend([0x55, 0xc4, 0, 0]); // idioma "und"
    });
    full_box(b, b"hdlr", 0, |b| {
        b.extend([0; 4]);
        b.extend(handler);
        b.extend([0; 12]);
        b.extend(name.as_bytes());
        b.push(0);
    });
}

fn data_information(b: &mut Vec<u8>) {
    mp4_box(b, b"dinf", |b| {
        full_box(b, b"dref", 0, |b| {
            words(b, &[1]);
            full_box(b, b"url ", 1, |_| {});
        });
    });
}

fn opus(b: &mut Vec<u8>) {
    mp4_box(b, b"Opus", |b| {
        b.extend([0, 0, 0, 0, 0, 0, 0, 1]);
        b.extend([0; 8]);
        b.extend([0, 2, 0, 16, 0, 0, 0, 0]); // 2 canais, 16 bits
        words(b, &[(AUDIO_TIMESCALE as u32) << 16]);
        mp4_box(b, b"dOps", |b| {
            b.extend([0, 2]); // versão, canais
            b.extend((OPUS_PRE_SKIP as u16).to_be_bytes());
            words(b, &[AUDIO_TIMESCALE as u32]);
            b.extend([0, 0, 0]); // ganho e mapeamento de canais
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_and_layout() {
        assert_eq!(runs([5, 5, 7].into_iter()), [(5, 2), (7, 1)]);
        assert_eq!(deltas(&[0, 1500, 1500], 4500), [1500, 1, 3000]);
        assert_eq!(scale(16_667, VIDEO_TIMESCALE), 1500);
        // Oscilação de 5 ms não mexe; 500 ms de silêncio vira espaço.
        assert_eq!(audio_ticks(&[0, 15_000, 20_000, 530_000]), [0, 480, 960, 25_440]);

        let format = VideoFormat { width: 64, height: 32, avcc: vec![1] };
        let mut writer = Mp4Writer::new(io::Cursor::new(Vec::new()), format, 100).unwrap();
        writer.video(&[1, 2, 3], 100, true).unwrap();
        writer.audio(&[4], 100).unwrap();
        writer.video(&[5, 6], 20_100, false).unwrap();
        let file = writer.finish(40_100).unwrap().into_inner();
        // ftyp, mdat com as amostras na ordem e moov até o fim exato do arquivo.
        assert_eq!(file[32..46], [0, 0, 0, 14, b'm', b'd', b'a', b't', 1, 2, 3, 4, 5, 6]);
        assert_eq!(u32::from_be_bytes(file[46..50].try_into().unwrap()) as usize, file.len() - 46);
        assert_eq!(&file[50..54], b"moov");
    }
}
