//! Consultas avulsas ao Windows, sem gravador: telas, programas com som, miniatura, lixeira e aviso na tela.

use std::{os::windows::ffi::OsStrExt, path::Path};

use crate::sys;

#[derive(Clone, Debug)]
pub struct Display {
    /// O mesmo depois de reiniciar, enquanto o monitor estiver na mesma porta.
    pub id: String,
    /// Pode vir vazio.
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Debug)]
pub struct AudioApp {
    pub exe: String,
    pub name: String,
    /// Tocando agora.
    pub active: bool,
}

/// BGRX, de cima para baixo.
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

pub fn list_displays() -> Vec<Display> {
    let empty = sys::Display { id: [0; 128], name: [0; 64], x: 0, y: 0, width: 0, height: 0 };
    let mut found = [empty; 16];
    // SAFETY: a capacidade passada é a do vetor.
    let count = unsafe { sys::ocs_list_displays(found.as_mut_ptr(), found.len() as i32) };
    let found = found.iter().take(count.max(0) as usize);
    let displays = found.map(|d| Display {
        id: text(&d.id),
        name: text(&d.name),
        x: d.x,
        y: d.y,
        width: d.width,
        height: d.height,
    });
    displays.collect()
}

/// Programas com sessão de áudio aberta, sem este processo e sem os do sistema.
pub fn list_audio_apps() -> Vec<AudioApp> {
    let mut found = vec![sys::AudioApp { exe: [0; 128], name: [0; 64], active: 0 }; 64];
    // SAFETY: a capacidade passada é a do vetor.
    let count = unsafe { sys::ocs_list_audio_apps(found.as_mut_ptr(), found.len() as i32) };
    let found = found.iter().take(count.max(0) as usize);
    found.map(|a| AudioApp { exe: text(&a.exe), name: text(&a.name), active: a.active != 0 }).collect()
}

/// Miniatura do Explorador de Arquivos, do maior tamanho que couber em `width` x `height`.
pub fn thumbnail(path: &Path, width: u32, height: u32) -> Option<Image> {
    let path = wide_path(path);
    let (mut width, mut height) = (width as i32, height as i32);
    // O Windows pode devolver a imagem um pouco maior que o pedido.
    let mut data = vec![0; (width * height * 4 * 4) as usize];
    // SAFETY: `path` termina em zero e o nativo escreve no máximo a capacidade informada.
    let bytes =
        unsafe { sys::ocs_thumbnail(path.as_ptr(), &mut width, &mut height, data.as_mut_ptr(), data.len() as i32) };
    data.truncate(bytes.max(0) as usize);
    (bytes > 0).then_some(Image { width: width as u32, height: height as u32, data })
}

/// Manda para a lixeira do Windows.
pub fn recycle(path: &Path) -> bool {
    let path = wide_path(path);
    // SAFETY: `path` termina em zero e vive durante a chamada.
    unsafe { sys::ocs_recycle(path.as_ptr()) != 0 }
}

/// Esconde no Explorador. `false` se não deu.
pub fn hide(path: &Path) -> bool {
    let path = wide_path(path);
    // SAFETY: `path` termina em zero e vive durante a chamada.
    unsafe { sys::ocs_hide(path.as_ptr()) != 0 }
}

/// Aviso no canto da tela em uso, por cima do jogo e sem tirar o foco dele. Some sozinho em ~4 s; um
/// novo aviso substitui o anterior. Não espera.
pub fn toast(title: &str, body: &str, ok: bool) {
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (title, body) = (wide(title), wide(body));
    // SAFETY: textos terminados em zero; o nativo copia antes de voltar.
    unsafe { sys::ocs_toast_show(title.as_ptr(), body.as_ptr(), i32::from(ok)) };
}

fn wide_path(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

fn text(wide: &[u16]) -> String {
    String::from_utf16_lossy(wide.split(|c| *c == 0).next().unwrap_or_default())
}
