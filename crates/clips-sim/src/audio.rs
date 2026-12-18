//! O áudio sai contínuo? Não grava nada em disco. O monitor fica aberto só para dar ritmo ao laço.

use std::time::{Duration, Instant};

use clip_core::capture::{AudioConfig, AudioTrack, NativeRecorder, Packet, Source, TickResult};

use crate::{args::Args, report::Report};

const PACKET_US: i64 = 10_000;

pub fn run(mut args: Args) -> Result<bool, String> {
    let seconds: u64 = args.number("--seconds", 10)?;
    let mic = args.flag("--mic");
    let denoise = !args.flag("--no-denoise");
    args.finish()?;

    let mut recorder = NativeRecorder::new().map_err(|e| e.to_string())?;
    recorder.open_source(&Source::PrimaryMonitor, false).map_err(|e| e.to_string())?;
    let config = AudioConfig { system: true, mic, mic_denoise: denoise, denoise_db: 40.0, ..AudioConfig::default() };
    recorder.start_audio(&config).map_err(|e| e.to_string())?;

    let mut pts: Vec<i64> = Vec::new();
    let mut bytes = 0;
    let mut peak_rms: f32 = 0.0;
    let (mut late, mut lag) = (0, 0.0f64);
    let start = Instant::now();
    let mut last_stats = start;
    while start.elapsed() < Duration::from_secs(seconds) {
        let tick = recorder.tick(16, |packet| {
            if let Packet::Audio { track: AudioTrack::Mix, data, pts_us } = packet {
                pts.push(pts_us);
                bytes += data.len();
            }
        });
        if !matches!(tick.result, TickResult::Frame | TickResult::Timeout) {
            return Err(format!("a captura parou: {:?}", tick.result));
        }
        if last_stats.elapsed() >= Duration::from_millis(200) {
            last_stats = Instant::now();
            let stats = recorder.take_audio_stats();
            late += stats.late_samples;
            lag = lag.max(stats.max_arrival_lag_ms);
            peak_rms = peak_rms.max(stats.rms);
        }
    }
    drop(recorder);

    // O instante sai de divisão inteira de amostras por 48 kHz: tolera 1 µs.
    let gaps = pts.windows(2).filter(|w| (w[1] - w[0] - PACKET_US).abs() > 1).count();
    let span_s = pts.last().zip(pts.first()).map_or(0.0, |(last, first)| (last - first) as f64 / 1e6);
    let per_second = if span_s > 0.0 { (pts.len() - 1) as f64 / span_s } else { 0.0 };
    let passed = gaps == 0 && late == 0 && span_s > seconds as f64 - 0.5;
    Report::new("audio")
        .value("mic", mic)
        .value("packets", pts.len())
        .decimal("packets_per_s", per_second)
        .decimal("span_s", span_s)
        .value("gaps", gaps)
        .value("late_samples", late)
        .decimal("max_arrival_lag_ms", lag)
        .decimal("kbps", bytes as f64 * 8.0 / span_s.max(0.001) / 1000.0)
        // 0 = nada tocava: a continuidade foi provada só com silêncio.
        .decimal("peak_rms_x1000", f64::from(peak_rms) * 1000.0)
        .print(passed);
    Ok(passed)
}
