//! Protocolo `clip:`, por onde a janela recebe vídeo e miniatura. Só alcança a pasta de clipes.
//!
//! O WebView2 toca sempre a primeira faixa de áudio do arquivo. Para ouvir só uma delas, as outras são
//! escondidas nos bytes servidos (`trak` vira `free`, do mesmo tamanho); o arquivo não muda.

use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

use clip_core::{
    capture::{thumbnail, AudioTrack, Image},
    library, reader, trim,
};
use percent_encoding::percent_decode_str;
use tauri::{
    http::{header, Request, Response, StatusCode},
    AppHandle, Manager,
};

use super::control::Control;

pub const SCHEME: &str = "clip";

/// Pedaço por resposta: o player pede o resto conforme toca, e nada do tamanho do clipe fica em RAM.
const MAX_CHUNK: u64 = 2 << 20;
const THUMBNAIL: (u32, u32) = (480, 270);

/// `clip://localhost/video/<nome>?audio=apps`, `clip://localhost/thumb/<nome>` e
/// `clip://localhost/original/<nome>?audio=mix` (original guardado de um clipe editado).
pub fn serve(app: &AppHandle, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let uri = request.uri();
    let mut parts = uri.path().trim_start_matches('/').splitn(2, '/');
    let (kind, name) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
    let name = percent_decode_str(name).decode_utf8_lossy();
    let mut folder = app.state::<Control>().settings().output.resolve(app);
    if kind == "original" {
        folder = trim::originals(&folder);
    }
    let Some(path) = library::resolve(&folder, &name) else { return status(StatusCode::BAD_REQUEST) };
    let response = match kind {
        "thumb" => thumbnail(&path, THUMBNAIL.0, THUMBNAIL.1).map(|image| bitmap(&image)),
        "video" | "original" => {
            let track = match uri.query() {
                Some("audio=apps") => AudioTrack::Apps,
                Some("audio=mic") => AudioTrack::Mic,
                _ => AudioTrack::Mix,
            };
            let range = request.headers().get(header::RANGE).and_then(|range| range.to_str().ok());
            video(&path, track, range).ok()
        }
        _ => None,
    };
    response.unwrap_or_else(|| status(StatusCode::NOT_FOUND))
}

fn status(status: StatusCode) -> Response<Vec<u8>> {
    let mut response = Response::new(Vec::new());
    *response.status_mut() = status;
    response
}

/// A tira de miniaturas do editor desenha o vídeo num canvas, e isso exige permissão de origem.
fn respond(
    status: StatusCode,
    kind: &str,
    headers: &[(header::HeaderName, String)],
    body: Vec<u8>,
) -> Response<Vec<u8>> {
    let mut response = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, kind)
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*");
    for (name, value) in headers {
        response = response.header(name, value);
    }
    response.body(body).unwrap_or_default()
}

fn video(path: &Path, track: AudioTrack, range: Option<&str>) -> io::Result<Response<Vec<u8>>> {
    let mut file = File::open(path)?;
    let size = file.metadata()?.len();
    let (status, start, end) = match range {
        None => (StatusCode::OK, 0, size),
        Some(range) => match parse_range(range, size) {
            Some((start, end)) => (StatusCode::PARTIAL_CONTENT, start, end.min(start + MAX_CHUNK)),
            None => return Ok(self::status(StatusCode::RANGE_NOT_SATISFIABLE)),
        },
    };
    file.seek(SeekFrom::Start(start))?;
    let mut body = Vec::with_capacity((end - start) as usize);
    file.take(end - start).read_to_end(&mut body)?;
    for (offset, byte) in hide_other_tracks(path, track) {
        if let Some(index) = offset.checked_sub(start).filter(|i| *i < body.len() as u64) {
            body[index as usize] = byte;
        }
    }
    let mut headers = vec![(header::ACCEPT_RANGES, "bytes".to_owned()), (header::CACHE_CONTROL, "no-store".to_owned())];
    if status == StatusCode::PARTIAL_CONTENT {
        headers.push((header::CONTENT_RANGE, format!("bytes {start}-{}/{size}", end - 1)));
    }
    Ok(respond(status, "video/mp4", &headers, body))
}

/// `bytes=início-[fim]` → início e fim exclusivo.
fn parse_range(range: &str, size: u64) -> Option<(u64, u64)> {
    let (start, end) = range.strip_prefix("bytes=")?.split_once('-')?;
    let (start, end) = match start.parse::<u64>() {
        Ok(start) => (start, end.parse::<u64>().map_or(size, |end| end.saturating_add(1).min(size))),
        // `bytes=-500`: os últimos 500.
        Err(_) => (size.saturating_sub(end.parse().ok()?), size),
    };
    (start < end).then_some((start, end))
}

/// Bytes a trocar na resposta para sobrar só `wanted`. Vazio se o clipe não tem essa faixa.
fn hide_other_tracks(path: &Path, wanted: AudioTrack) -> Vec<(u64, u8)> {
    /// `trak` (8) + `tkhd` (8) + versão (1): último byte das flags, que liga a faixa.
    const FLAGS: u64 = 8 + 8 + 3;
    let Ok(clip) = reader::read(path) else { return Vec::new() };
    if clip.audio.len() < 2 || !clip.audio.iter().any(|a| a.kind == wanted) {
        return Vec::new();
    }
    let changes = clip.audio.iter().flat_map(|audio| {
        if audio.kind == wanted {
            vec![(audio.trak_offset + FLAGS, 3)]
        } else {
            (4..).map(|i| audio.trak_offset + i).zip(*b"free").collect()
        }
    });
    changes.collect()
}

/// BMP: sem compressão e sem codificador. A imagem tem ~500 KB e não sai desta máquina.
fn bitmap(image: &Image) -> Response<Vec<u8>> {
    const HEADER: u32 = 14 + 40;
    let mut file = Vec::with_capacity(HEADER as usize + image.data.len());
    file.extend(b"BM");
    for value in [HEADER + image.data.len() as u32, 0, HEADER, 40, image.width] {
        file.extend(value.to_le_bytes());
    }
    // Altura negativa = de cima para baixo.
    file.extend((-(image.height as i32)).to_le_bytes());
    file.extend([1, 0, 32, 0]);
    file.extend([0; 24]);
    file.extend(&image.data);
    respond(StatusCode::OK, "image/bmp", &[(header::CACHE_CONTROL, "max-age=3600".to_owned())], file)
}
