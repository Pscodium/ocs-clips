//! Espelho de `native/src/ocs_capture.h`. Mudou lá, mudar aqui.

use std::ffi::{c_char, c_void};

pub type LogFn = extern "C" fn(level: i32, utf8: *const c_char);
pub type PacketFn = extern "C" fn(user: *mut c_void, data: *const u8, len: usize, pts_us: i64);

#[repr(C)]
pub struct OcsRecorder {
    _opaque: [u8; 0],
}

#[repr(C)]
pub struct SourceConfig {
    pub size: u32,
    pub monitor: i32,
    pub hwnd: u64,
    pub cursor: i32,
}

#[repr(C)]
pub struct EncoderConfig {
    pub size: u32,
    pub fps: u32,
    pub bitrate_bps: u32,
}

#[repr(C)]
pub struct AudioConfig {
    pub size: u32,
    pub system_audio: i32,
    pub mic: i32,
    pub mic_denoise: i32,
}

#[repr(C)]
#[derive(Default)]
pub struct TickInfo {
    pub width: i32,
    pub height: i32,
    pub encode_us: u32,
    pub latency_us: u32,
    pub minor: i32,
}

#[repr(C)]
#[derive(Default)]
pub struct AudioStats {
    pub max_arrival_lag_ms: f64,
    pub late_samples: i64,
    pub rms: f32,
}

/// Monitor, em coordenadas da tela virtual.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Monitor {
    pub index: i32,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Janela, em coordenadas da tela virtual. `frame_*` é o canto do que a captura entrega.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Window {
    pub hwnd: u64,
    pub client_x: i32,
    pub client_y: i32,
    pub frame_x: i32,
    pub frame_y: i32,
}

extern "C" {
    pub fn ocs_set_logger(f: Option<LogFn>);
    pub fn ocs_app_name(hwnd: u64, out: *mut u16, capacity: i32) -> i32;
    pub fn ocs_now_us() -> i64;
    pub fn ocs_list_monitors(out: *mut Monitor, capacity: i32) -> i32;
    pub fn ocs_find_window(title: *const u16, out: *mut Window) -> i32;
    pub fn ocs_is_exclusive_fullscreen() -> i32;
    pub fn ocs_recorder_new() -> *mut OcsRecorder;
    pub fn ocs_recorder_free(r: *mut OcsRecorder);
    pub fn ocs_recorder_open_source(
        r: *mut OcsRecorder,
        config: *const SourceConfig,
        width: *mut i32,
        height: *mut i32,
    ) -> i32;
    pub fn ocs_recorder_start_encoder(r: *mut OcsRecorder, config: *const EncoderConfig, kind: *mut i32) -> i32;
    pub fn ocs_recorder_has_encoder(r: *mut OcsRecorder) -> i32;
    pub fn ocs_recorder_start_audio(r: *mut OcsRecorder, config: *const AudioConfig) -> i32;
    pub fn ocs_recorder_stop_audio(r: *mut OcsRecorder);
    pub fn ocs_recorder_force_keyframe(r: *mut OcsRecorder);
    pub fn ocs_recorder_tick(
        r: *mut OcsRecorder,
        timeout_ms: u32,
        user: *mut c_void,
        video: PacketFn,
        audio: PacketFn,
        info: *mut TickInfo,
    ) -> i32;
    pub fn ocs_recorder_audio_stats(r: *mut OcsRecorder, out: *mut AudioStats);
}
