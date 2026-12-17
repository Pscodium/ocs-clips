//! Win32 pontual da casca do app.

use std::{ffi::c_void, ptr};

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> *mut c_void;
    fn SetProcessWorkingSetSize(process: *mut c_void, min: usize, max: usize) -> i32;
}

#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(sound: *const u8, module: *mut c_void, flags: u32) -> i32;
}

#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(
        key: isize,
        subkey: *const u16,
        value: *const u16,
        flags: u32,
        kind: *mut u32,
        data: *mut u32,
        size: *mut u32,
    ) -> i32;
}

/// Devolve as páginas paradas ao Windows; o que ainda for usado volta sozinho.
pub fn trim_working_set() {
    // SAFETY: o pseudo-handle é sempre válido, e a chamada não toca em memória do chamador.
    unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
}

/// Toca um WAV da memória sem esperar o fim.
pub fn play_wav(wav: &'static [u8]) {
    const SND_ASYNC: u32 = 0x0001;
    const SND_NODEFAULT: u32 = 0x0002;
    const SND_MEMORY: u32 = 0x0004;
    // SAFETY: WAV completo e `'static`, como o modo assíncrono exige.
    unsafe { PlaySoundW(wav.as_ptr(), ptr::null_mut(), SND_ASYNC | SND_NODEFAULT | SND_MEMORY) };
}

pub fn prefers_dark() -> bool {
    const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
    const RRF_RT_REG_DWORD: u32 = 0x10;
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let value = wide("AppsUseLightTheme");
    let (mut light, mut size) = (1u32, 4u32);
    // SAFETY: textos terminados em zero e saída de 4 bytes, o tamanho de um DWORD.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            ptr::null_mut(),
            &mut light,
            &mut size,
        )
    };
    light == 0
}
