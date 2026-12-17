//! O MP4 sai certo, e salvar atrapalha a captura? Usa o gravador inteiro, como o app fará.

use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::{channel, Receiver},
    thread,
    time::{Duration, Instant},
};

use clip_core::{
    capture::{self, AudioConfig, ProcessStats, Source},
    profile::{Quality, KEYFRAME_INTERVAL},
    recorder::{Config, Event, Recorder, State},
    save::SavedClip,
};

use crate::{args::Args, encode::OutputFolder, frames, gamesim::Gamesim, report::Report};

/// Pedir → arquivo pronto (docs/perf.md).
const MAX_SAVE: Duration = Duration::from_millis(500);
const MAX_SKIPPED: f64 = 0.005;
const EVENT_TIMEOUT: Duration = Duration::from_secs(15);

pub fn run(mut args: Args) -> Result<bool, String> {
    let seconds: u64 = args.number("--seconds", 10)?;
    let duration: u64 = args.number("--duration", seconds)?;
    // Salvamentos no meio da gravação. O clipe final cobre todos: se salvar atrapalhasse, faltaria quadro nele.
    let saves: u32 = args.number("--saves", 2)?;
    let load: u32 = args.number("--load", 0)?;
    let gamesim = args.option("--gamesim")?;
    let keep = args.option("--keep")?;
    let borderless = args.flag("--borderless");
    let quality = if args.flag("--max") { Quality::Max } else { Quality::High };
    args.finish()?;

    let folder = OutputFolder::new(keep)?;
    let game = gamesim.map(|exe| Gamesim::start(&exe, load, seconds as u32 + 30, borderless)).transpose()?;

    let (events, received) = channel();
    let config = Config {
        source: Source::PrimaryMonitor,
        cursor: true,
        quality,
        fps: 60,
        // Microfone nunca: só com pedido do usuário, no comando `audio`.
        audio: AudioConfig { system: true, mic: false, mic_denoise: false },
        duration: Duration::from_secs(duration),
    };
    let recorder = Recorder::start(config, move |event| {
        let _ = events.send(event);
    })
    .map_err(|e| e.to_string())?;
    let mut problems = Vec::new();
    wait_for(&received, &mut problems, |event| matches!(event, Event::State(State::Recording { .. })).then_some(()))?;

    let started = Instant::now();
    let cpu_start = ProcessStats::now().cpu_ms;
    let mut slowest = Duration::ZERO;
    let mut middle = ProcessStats::default();
    for number in 1..=saves + 1 {
        let at = Duration::from_secs(seconds) * number / (saves + 1);
        thread::sleep(at.saturating_sub(started.elapsed()));
        // Compara com o fim para ver se a memória cresce.
        if number == saves / 2 + 1 {
            middle = ProcessStats::now();
        }
        let asked = Instant::now();
        recorder.save(folder.path.clone(), format!("clipe {number}")).map_err(|e| e.to_string())?;
        if number <= saves {
            let clip = wait_for(&received, &mut problems, saved)?;
            slowest = slowest.max(asked.elapsed());
            check_file(&clip.path)?;
        }
    }
    let end = ProcessStats::now();
    let elapsed = started.elapsed();
    let clip = wait_for(&received, &mut problems, saved)?;
    let window = game.as_ref().map(|game| game.window);
    drop(recorder);
    drop(game);

    let info = check_file(&clip.path)?;
    let expected = duration.min(elapsed.as_secs()) as f64;
    let margin = KEYFRAME_INTERVAL.as_secs_f64() + 0.5;
    let mut passed = problems.is_empty()
        && info.starts_with_keyframe
        && info.decode_errors == 0
        && (-0.5..=margin).contains(&(info.duration - expected))
        && info.streams == "h264 opus"
        && slowest < MAX_SAVE
        && !leftovers(&folder.path);
    let mut report = Report::new("clip")
        .text("streams", &info.streams)
        .decimal("duration_s", info.duration)
        .decimal("expected_s", expected)
        .value("starts_with_keyframe", info.starts_with_keyframe)
        .value("decode_errors", info.decode_errors)
        .decimal("size_mb", clip.size as f64 / 1e6)
        .value("write_ms", clip.took.as_millis())
        .value("slowest_save_ms", slowest.as_millis())
        .decimal("cpu_core_percent", (end.cpu_ms - cpu_start) / elapsed.as_secs_f64() / 10.0)
        .memory("middle", middle)
        .memory("end", end)
        .text("problems", problems.join("; "));
    if let Some(window) = window {
        let frames = frames::count(&clip.path, window.client_x, window.client_y)?;
        passed &= frames.skipped as f64 <= frames.in_span as f64 * MAX_SKIPPED;
        report = frames.report(report);
    }
    report.print(passed);
    Ok(passed)
}

fn saved(event: &Event) -> Option<SavedClip> {
    match event {
        Event::Saved(clip) => Some(clip.clone()),
        _ => None,
    }
}

/// Espera um evento e guarda tudo que indica defeito.
fn wait_for<T>(
    events: &Receiver<Event>,
    problems: &mut Vec<String>,
    wanted: impl Fn(&Event) -> Option<T>,
) -> Result<T, String> {
    loop {
        let event = events.recv_timeout(EVENT_TIMEOUT).map_err(|_| "o gravador não respondeu")?;
        if let Some(found) = wanted(&event) {
            return Ok(found);
        }
        match event {
            Event::State(State::Starting | State::Recording { .. }) => {}
            Event::SaveFailed(e) => return Err(format!("salvamento falhou: {e}")),
            other => problems.push(format!("{other:?}").replace('"', "'")),
        }
    }
}

struct Info {
    streams: String,
    duration: f64,
    starts_with_keyframe: bool,
    decode_errors: usize,
}

fn check_file(path: &Path) -> Result<Info, String> {
    let probe = |entries: &str, extra: &[&str]| -> Result<String, String> {
        let output = Command::new("ffprobe")
            .args(["-v", "error", "-show_entries", entries, "-of", "default=nw=1:nk=1"])
            .args(extra)
            .arg(path)
            .output()
            .map_err(|e| format!("ffprobe não rodou: {e}"))?;
        Ok(String::from_utf8_lossy(&output.stdout).split_whitespace().collect::<Vec<_>>().join(" "))
    };
    // `-xerror` não: queremos contar tudo. Decodifica vídeo e áudio inteiros.
    let decode = Command::new("ffmpeg")
        .args(["-v", "warning", "-i"])
        .arg(path)
        .args(["-fps_mode", "passthrough", "-enc_time_base:v", "demux", "-f", "null", "-"])
        .output()
        .map_err(|e| format!("ffmpeg não rodou: {e}"))?;
    let messages = String::from_utf8_lossy(&decode.stderr).into_owned();
    if !messages.is_empty() {
        eprintln!("{messages}");
    }
    let first = probe("packet=flags", &["-select_streams", "v", "-read_intervals", "%+#1"])?;
    Ok(Info {
        streams: probe("stream=codec_name", &[])?,
        duration: probe("format=duration", &[])?.parse().map_err(|_| "ffprobe não leu a duração")?,
        starts_with_keyframe: first.starts_with('K'),
        decode_errors: messages.lines().count(),
    })
}

/// Sobrou `.part` na pasta ou arquivo de buffer deste processo na pasta temporária?
fn leftovers(folder: &Path) -> bool {
    let any = |folder: PathBuf, test: &dyn Fn(&str) -> bool| {
        std::fs::read_dir(folder).is_ok_and(|entries| entries.flatten().any(|e| test(&e.file_name().to_string_lossy())))
    };
    let buffer = format!("ocs-clips-{}-", std::process::id());
    any(folder.into(), &|name| name.ends_with(".part")) || any(std::env::temp_dir(), &|name| name.starts_with(&buffer))
}

/// Nome que o app daria agora, para conferir a detecção do programa em primeiro plano.
pub fn name(args: Args) -> Result<bool, String> {
    args.finish()?;
    println!("{}", clip_core::save::clean_name(&clip_core::save::clip_name()));
    Ok(capture::foreground_app_name().is_some())
}
