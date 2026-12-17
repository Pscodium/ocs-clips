//! Consumo do próprio processo, para o simulador e o resumo do gravador.

use std::ffi::c_void;

#[repr(C)]
#[derive(Default)]
struct MemoryCounters {
    cb: u32,
    page_fault_count: u32,
    peak_working_set: usize,
    working_set: usize,
    quota: [usize; 4],
    pagefile_usage: usize,
    peak_pagefile_usage: usize,
    private_usage: usize,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> *mut c_void;
    fn K32GetProcessMemoryInfo(process: *mut c_void, counters: *mut MemoryCounters, size: u32) -> i32;
    fn GetLocalTime(time: *mut LocalTime);
    fn GetProcessTimes(
        process: *mut c_void,
        created: *mut u64,
        exited: *mut u64,
        kernel: *mut u64,
        user: *mut u64,
    ) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn SetProcessDpiAwarenessContext(context: isize) -> i32;
}

/// Hora local (SYSTEMTIME). A std não converte fuso, e uma crate de data seria exagero para um nome.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct LocalTime {
    pub year: u16,
    pub month: u16,
    pub day_of_week: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub milliseconds: u16,
}

pub fn local_time() -> LocalTime {
    let mut time = LocalTime::default();
    // SAFETY: mesmo layout de SYSTEMTIME.
    unsafe { GetLocalTime(&mut time) };
    time
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ProcessStats {
    pub working_set: usize,
    pub private: usize,
    /// Tempo de CPU somado em todos os núcleos, em ms.
    pub cpu_ms: f64,
}

impl ProcessStats {
    pub fn now() -> Self {
        let mut memory = MemoryCounters { cb: size_of::<MemoryCounters>() as u32, ..Default::default() };
        // FILETIME são dois u32 em ordem little-endian: cabe num u64, em unidades de 100 ns.
        let (mut created, mut exited, mut kernel, mut user) = (0, 0, 0, 0);
        // SAFETY: estruturas locais com o tamanho informado; o pseudo-handle não precisa ser fechado.
        unsafe {
            let process = GetCurrentProcess();
            K32GetProcessMemoryInfo(process, &mut memory, memory.cb);
            GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user);
        }
        Self {
            working_set: memory.working_set,
            private: memory.private_usage,
            cpu_ms: (kernel + user) as f64 / 10_000.0,
        }
    }
}

/// Coordenadas físicas por monitor, para binário sem manifesto. O app Tauri já é assim.
pub fn enable_dpi_awareness() {
    const PER_MONITOR_AWARE_V2: isize = -4;
    // SAFETY: sem pré-condições; falha se o processo já escolheu, e não há o que fazer.
    unsafe { SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2) };
}
