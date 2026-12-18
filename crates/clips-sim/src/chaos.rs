//! Ligar e desligar o gravador derruba ou vaza? Cada ciclo liga, salva um clipe e desliga logo em
//! seguida, com o salvamento ainda em andamento.

use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    thread,
    time::Duration,
};

use clip_core::{
    capture::{AudioConfig, ProcessStats, Source},
    profile::Quality,
    recorder::{Config, Event, Recorder},
};

use crate::{args::Args, encode::OutputFolder, gamesim::Gamesim, report::Report};

/// Os primeiros ciclos carregam driver e DLLs; a partir daqui a memória tem que estabilizar.
const WARMUP_CYCLES: usize = 4;
const MAX_GROWTH_MB: f64 = 0.5;
/// O driver de vídeo só devolve a memória alguns segundos depois de soltar o device. Medir antes disso dá
/// ±3 MB por ciclo de puro ruído.
const SETTLE: Duration = Duration::from_secs(10);

pub fn run(mut args: Args) -> Result<bool, String> {
    let cycles: usize = args.number("--cycles", 12)?;
    let gamesim = args.option("--gamesim")?;
    args.finish()?;
    if cycles <= WARMUP_CYCLES {
        return Err(format!("--cycles precisa ser maior que {WARMUP_CYCLES}"));
    }

    let game = gamesim.map(|exe| Gamesim::start(&exe, 0, cycles as u32 * 2 + 30, false)).transpose()?;
    let folder = OutputFolder::new(None)?;
    let mut warm = ProcessStats::default();
    let saved = Arc::new(AtomicUsize::new(0));
    for cycle in 0..cycles {
        let source = match &game {
            Some(game) if cycle % 2 == 1 => Source::Window(game.window.hwnd),
            _ => Source::PrimaryMonitor,
        };
        let quality = if cycle % 3 == 0 { Quality::Max } else { Quality::High };
        one_cycle(source, quality, folder.path.clone(), saved.clone()).map_err(|e| format!("ciclo {cycle}: {e}"))?;
        if cycle + 1 == WARMUP_CYCLES {
            thread::sleep(SETTLE);
            warm = ProcessStats::now();
        }
    }
    drop(game);

    thread::sleep(SETTLE);
    let last = ProcessStats::now();
    let growth_mb = (last.private as f64 - warm.private as f64) / (cycles - WARMUP_CYCLES) as f64 / (1024.0 * 1024.0);
    let not_saved = cycles - saved.load(Ordering::SeqCst);
    let passed = not_saved == 0 && growth_mb < MAX_GROWTH_MB;
    Report::new("chaos")
        .value("cycles", cycles)
        .value("cycles_without_clip", not_saved)
        .memory("warm", warm)
        .memory("last", last)
        .decimal("growth_mb_per_cycle", growth_mb)
        .print(passed);
    Ok(passed)
}

fn one_cycle(source: Source, quality: Quality, folder: PathBuf, saved: Arc<AtomicUsize>) -> Result<(), String> {
    let config = Config {
        source,
        cursor: true,
        quality,
        fps: 60,
        audio: AudioConfig { system: true, ..AudioConfig::default() },
        duration: Duration::from_secs(15),
        mic_level: Default::default(),
    };
    let recorder = Recorder::start(config, move |event| {
        if matches!(event, Event::Saved(_)) {
            saved.fetch_add(1, Ordering::SeqCst);
        }
    })
    .map_err(|e| e.to_string())?;
    thread::sleep(Duration::from_millis(900));
    recorder.save(folder, "ciclo".into()).map_err(|e| e.to_string())
}
