//! Camada segura sobre o C++ de captura (`native/`). Todo `unsafe` do gravador mora aqui.

mod process;
mod shell;
mod sys;

use std::{
    ffi::{c_char, c_void, CStr},
    marker::PhantomData,
    ptr::NonNull,
    sync::OnceLock,
};

pub use process::{enable_dpi_awareness, local_time, LocalTime, ProcessStats};
pub use shell::{hide, list_audio_apps, list_displays, recycle, thumbnail, toast, AudioApp, Display, Image};
pub use sys::{Monitor, Window};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogLevel {
    Error,
    Warn,
    Info,
    Debug,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// Argumento ou ordem de chamada errada: erro de programação.
    Invalid,
    Device,
    Source,
    Encoder,
    Audio,
    Native(i32),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Invalid => f.write_str("chamada inválida ao gravador nativo"),
            Error::Device => f.write_str("não foi possível criar o device D3D11"),
            Error::Source => f.write_str("a fonte não pôde ser capturada"),
            Error::Encoder => f.write_str("nenhum encoder H.264 disponível"),
            Error::Audio => f.write_str("a captura de áudio não iniciou"),
            Error::Native(code) => write!(f, "erro nativo {code}"),
        }
    }
}

impl std::error::Error for Error {}

fn check(code: i32) -> Result<(), Error> {
    match code {
        0 => Ok(()),
        1 => Err(Error::Invalid),
        2 => Err(Error::Device),
        3 => Err(Error::Source),
        4 => Err(Error::Encoder),
        5 => Err(Error::Audio),
        other => Err(Error::Native(other)),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    PrimaryMonitor,
    Monitor(i32),
    /// Pelo `id` de [`list_displays`]. Desconectado, vale o principal.
    Display(String),
    Window(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncoderKind {
    Nvenc,
    HardwareMft,
    Cpu,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioConfig {
    pub system: bool,
    pub mic: bool,
    pub mic_denoise: bool,
    /// Quanto o ruído é atenuado.
    pub denoise_db: f32,
    /// Microfone abaixo deste nível fica mudo.
    pub gate_db: Option<f32>,
    pub gain_db: f32,
    /// Executáveis fora da mixagem.
    pub excluded: Vec<String>,
}

impl AudioConfig {
    /// Se trocar por `other` exige reabrir as fontes, com um corte curto no som.
    pub fn needs_restart(&self, other: &Self) -> bool {
        (self.system, self.mic, self.mic_denoise) != (other.system, other.mic, other.mic_denoise)
    }

    fn with_native<T>(&self, call: impl FnOnce(&sys::AudioConfig) -> T) -> T {
        const GATE_OFF: f32 = -200.0;
        let excluded = wide(&self.excluded.join("\n"));
        call(&sys::AudioConfig {
            size: size_of::<sys::AudioConfig>() as u32,
            system_audio: self.system.into(),
            mic: self.mic.into(),
            mic_denoise: self.mic_denoise.into(),
            denoise_db: self.denoise_db,
            gate_db: self.gate_db.unwrap_or(GATE_OFF),
            gain_db: self.gain_db,
            excluded: excluded.as_ptr(),
        })
    }
}

/// Faixa de áudio do clipe. Com uma fonte só, existe apenas a `Mix`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioTrack {
    Mix,
    Apps,
    Mic,
}

impl AudioTrack {
    pub const ALL: [Self; 3] = [Self::Mix, Self::Apps, Self::Mic];
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// `data` aponta para memória do nativo: copiar antes de guardar. `pts_us` é QPC em µs.
pub enum Packet<'a> {
    /// H.264 Annex-B de um quadro.
    Video { data: &'a [u8], pts_us: i64 },
    /// Opus de 10 ms.
    Audio { track: AudioTrack, data: &'a [u8], pts_us: i64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TickResult {
    Frame,
    /// Tela parada: normal.
    Timeout,
    /// Reabrir a fonte. O encoder é mantido se o tamanho não mudou.
    AccessLost,
    /// Soltar este `NativeRecorder` e criar outro.
    DeviceLost,
    WindowClosed,
    /// Recriar o encoder no tamanho novo.
    Resized,
    Error,
}

#[derive(Clone, Copy, Debug)]
pub struct Tick {
    pub result: TickResult,
    pub width: u32,
    pub height: u32,
    /// Tempo que o encode prendeu esta thread, se o quadro foi aceito.
    pub encode_us: Option<u32>,
    /// Do quadro aceito até a entrega do pacote. Inclui a espera pela volta seguinte do laço.
    pub latency_us: Option<u32>,
    /// Mudança pequena na tela, que só usa cota de fps sobrando. Na captura de janela é sempre `false`.
    pub minor: bool,
    /// Nível do microfone em dBFS, já filtrado. -100 = silêncio ou desligado.
    pub mic_db: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct AudioStats {
    pub max_arrival_lag_ms: f64,
    /// Amostras perdidas por chegarem tarde ao mixer. Tem que ser 0.
    pub late_samples: i64,
    pub rms: f32,
}

/// Agora, no mesmo relógio dos `pts_us`.
pub fn now_us() -> i64 {
    // SAFETY: sem pré-condições.
    unsafe { sys::ocs_now_us() }
}

/// Programa em primeiro plano. `None` na área de trabalho ou se for este processo.
pub fn foreground_app_name() -> Option<String> {
    let mut name = [0u16; 256];
    // SAFETY: o nativo escreve no máximo a capacidade informada.
    let length = unsafe { sys::ocs_app_name(0, name.as_mut_ptr(), name.len() as i32) };
    (length > 0).then(|| String::from_utf16_lossy(&name[..length as usize]))
}

/// Gravador nativo. Pertence à thread que o criou: o `PhantomData` o torna `!Send` e `!Sync`, então
/// o compilador impede o uso em outra thread. No ocs-screen isso causava crash no driver.
pub struct NativeRecorder {
    raw: NonNull<sys::OcsRecorder>,
    _thread_bound: PhantomData<*mut ()>,
}

impl NativeRecorder {
    pub fn new() -> Result<Self, Error> {
        // SAFETY: sem pré-condições; nulo é tratado.
        let raw = unsafe { sys::ocs_recorder_new() };
        NonNull::new(raw).map(|raw| Self { raw, _thread_bound: PhantomData }).ok_or(Error::Device)
    }

    /// Abre (ou reabre) a fonte e devolve largura e altura.
    pub fn open_source(&mut self, source: &Source, cursor: bool) -> Result<(u32, u32), Error> {
        let (monitor, hwnd) = match source {
            Source::PrimaryMonitor | Source::Display(_) => (-1, 0),
            Source::Monitor(index) => (*index, 0),
            Source::Window(hwnd) => (0, *hwnd),
        };
        let id = if let Source::Display(id) = source { Some(wide(id)) } else { None };
        let display = id.as_ref().map_or(std::ptr::null(), |id| id.as_ptr());
        let size = size_of::<sys::SourceConfig>() as u32;
        let config = sys::SourceConfig { size, monitor, hwnd, cursor: cursor.into(), display };
        let (mut width, mut height) = (0, 0);
        // SAFETY: `raw` é válido enquanto `self` existir; os ponteiros vivem durante a chamada.
        check(unsafe { sys::ocs_recorder_open_source(self.raw.as_ptr(), &config, &mut width, &mut height) })?;
        Ok((width as u32, height as u32))
    }

    pub fn start_encoder(&mut self, fps: u32, bitrate_bps: u32) -> Result<EncoderKind, Error> {
        let config = sys::EncoderConfig { size: size_of::<sys::EncoderConfig>() as u32, fps, bitrate_bps };
        let mut kind = 0;
        // SAFETY: idem `open_source`.
        check(unsafe { sys::ocs_recorder_start_encoder(self.raw.as_ptr(), &config, &mut kind) })?;
        Ok(match kind {
            0 => EncoderKind::Nvenc,
            1 => EncoderKind::HardwareMft,
            _ => EncoderKind::Cpu,
        })
    }

    /// `false` depois de `open_source` com tamanho ou tipo de fonte diferente.
    pub fn has_encoder(&self) -> bool {
        // SAFETY: `raw` é válido enquanto `self` existir.
        unsafe { sys::ocs_recorder_has_encoder(self.raw.as_ptr()) != 0 }
    }

    /// Bloqueia até a primeira varredura das fontes de áudio.
    pub fn start_audio(&mut self, audio: &AudioConfig) -> Result<(), Error> {
        // SAFETY: idem `open_source`.
        check(audio.with_native(|config| unsafe { sys::ocs_recorder_start_audio(self.raw.as_ptr(), config) }))
    }

    /// Exclusões e valores em dB, sem interromper o som (ver [`AudioConfig::needs_restart`]).
    pub fn update_audio(&mut self, audio: &AudioConfig) {
        // SAFETY: idem `open_source`.
        audio.with_native(|config| unsafe { sys::ocs_recorder_update_audio(self.raw.as_ptr(), config) });
    }

    pub fn stop_audio(&mut self) {
        // SAFETY: `raw` é válido enquanto `self` existir.
        unsafe { sys::ocs_recorder_stop_audio(self.raw.as_ptr()) }
    }

    pub fn force_keyframe(&mut self) {
        // SAFETY: `raw` é válido enquanto `self` existir.
        unsafe { sys::ocs_recorder_force_keyframe(self.raw.as_ptr()) }
    }

    /// Uma volta: espera até `timeout_ms` por um quadro, codifica e entrega os pacotes prontos.
    pub fn tick<F: FnMut(Packet<'_>)>(&mut self, timeout_ms: u32, mut on_packet: F) -> Tick {
        let mut info = sys::TickInfo::default();
        let user = (&raw mut on_packet).cast::<c_void>();
        // SAFETY: os callbacks só rodam dentro desta chamada, nesta thread, e `user` aponta para
        // `on_packet`, que vive até o fim da função. `F` é o mesmo tipo nos três lugares.
        let code = unsafe {
            sys::ocs_recorder_tick(
                self.raw.as_ptr(),
                timeout_ms,
                user,
                video_trampoline::<F>,
                audio_trampoline::<F>,
                &mut info,
            )
        };
        Tick {
            result: match code {
                0 => TickResult::Frame,
                1 => TickResult::Timeout,
                2 => TickResult::AccessLost,
                3 => TickResult::DeviceLost,
                4 => TickResult::WindowClosed,
                5 => TickResult::Resized,
                _ => TickResult::Error,
            },
            width: info.width as u32,
            height: info.height as u32,
            encode_us: (info.encode_us > 0).then_some(info.encode_us),
            latency_us: (info.latency_us > 0).then_some(info.latency_us),
            minor: info.minor != 0,
            mic_db: info.mic_db,
        }
    }

    /// Diagnóstico do mixer desde a última leitura.
    pub fn take_audio_stats(&mut self) -> AudioStats {
        let mut stats = sys::AudioStats::default();
        // SAFETY: idem `open_source`.
        unsafe { sys::ocs_recorder_audio_stats(self.raw.as_ptr(), &mut stats) };
        AudioStats { max_arrival_lag_ms: stats.max_arrival_lag_ms, late_samples: stats.late_samples, rms: stats.rms }
    }
}

impl Drop for NativeRecorder {
    fn drop(&mut self) {
        // SAFETY: dono único; como é `!Send`, roda na thread que criou.
        unsafe { sys::ocs_recorder_free(self.raw.as_ptr()) }
    }
}

extern "C" fn video_trampoline<F: FnMut(Packet<'_>)>(user: *mut c_void, data: *const u8, len: usize, pts_us: i64) {
    // SAFETY: `user` é o `F` passado por `tick` e `data` vale por `len` bytes durante a chamada.
    let (on_packet, data) = unsafe { (&mut *user.cast::<F>(), slice(data, len)) };
    on_packet(Packet::Video { data, pts_us });
}

extern "C" fn audio_trampoline<F: FnMut(Packet<'_>)>(
    user: *mut c_void,
    track: i32,
    data: *const u8,
    len: usize,
    pts_us: i64,
) {
    // SAFETY: idem `video_trampoline`.
    let (on_packet, data) = unsafe { (&mut *user.cast::<F>(), slice(data, len)) };
    let track = match track {
        1 => AudioTrack::Apps,
        2 => AudioTrack::Mic,
        _ => AudioTrack::Mix,
    };
    on_packet(Packet::Audio { track, data, pts_us });
}

/// Pacote vazio pode vir com ponteiro nulo, que `from_raw_parts` não aceita.
///
/// # Safety
/// Com `len > 0`, `data` precisa valer por `len` bytes durante o uso.
unsafe fn slice<'a>(data: *const u8, len: usize) -> &'a [u8] {
    if len == 0 {
        &[]
    } else {
        // SAFETY: garantido por quem chama.
        unsafe { std::slice::from_raw_parts(data, len) }
    }
}

static LOGGER: OnceLock<fn(LogLevel, &str)> = OnceLock::new();

/// Registra o logger do nativo, uma vez por processo. Pode ser chamado de qualquer thread nativa.
pub fn set_logger(logger: fn(LogLevel, &str)) {
    if LOGGER.set(logger).is_ok() {
        // SAFETY: função estática, válida durante todo o processo.
        unsafe { sys::ocs_set_logger(Some(log_trampoline)) }
    }
}

extern "C" fn log_trampoline(level: i32, text: *const c_char) {
    let Some(logger) = LOGGER.get() else { return };
    // SAFETY: o nativo entrega texto terminado em nulo, válido durante a chamada.
    let text = unsafe { CStr::from_ptr(text) }.to_string_lossy();
    let level = match level {
        0 => LogLevel::Error,
        1 => LogLevel::Warn,
        2 => LogLevel::Info,
        _ => LogLevel::Debug,
    };
    logger(level, &text);
}

pub fn list_monitors() -> Vec<Monitor> {
    let mut monitors = [Monitor::default(); 16];
    // SAFETY: a capacidade passada é a do vetor.
    let count = unsafe { sys::ocs_list_monitors(monitors.as_mut_ptr(), monitors.len() as i32) };
    monitors[..(count.max(0) as usize).min(monitors.len())].to_vec()
}

/// Janela de topo com exatamente este título.
pub fn find_window(title: &str) -> Option<Window> {
    let title = wide(title);
    let mut window = Window::default();
    // SAFETY: `title` termina em nulo e vive durante a chamada.
    let found = unsafe { sys::ocs_find_window(title.as_ptr(), &mut window) };
    (found != 0).then_some(window)
}

/// Tela cheia exclusiva em uso: nem DXGI nem WGC recebem esses quadros.
pub fn is_exclusive_fullscreen() -> bool {
    // SAFETY: sem pré-condições.
    unsafe { sys::ocs_is_exclusive_fullscreen() != 0 }
}
