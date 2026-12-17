//! Simulações do ocs-clips: roda o pipeline real contra uma fonte conhecida e mede.
//! Uma linha de JSON no stdout; código de saída 1 se reprovar, 2 se não conseguiu rodar.

mod args;
mod audio;
mod chaos;
mod clip;
mod encode;
mod frames;
mod gamesim;
mod report;

use std::{path::Path, process::ExitCode};

use args::Args;
use clip_core::capture::{self, LogLevel};

const HELP: &str = "\
clips-sim <comando> [opções]

ATENÇÃO: captura a tela e o áudio reais. Vídeo só em pasta temporária, apagada no fim.

  encode    a captura acompanha a fonte?
      --seconds 10  --fps 60  --quality high|max  --source monitor|window
      --gamesim <exe>  fonte conhecida (abre janela); conta quadros pulados
      --borderless     jogo cobrindo o monitor principal (toma a tela)
      --load 0         peso do jogo na GPU: 4000 pesado, 12000 satura uma RTX 3060
      --no-audio       só vídeo
      --no-cursor      sem o mouse no vídeo
      --keep <pasta>   guarda o .h264 (contém a tela real)
  clip      o MP4 sai certo, e salvar atrapalha a captura?
      --seconds 10  --duration <seconds>  --saves 2 (no meio da gravação)  --max
      --gamesim <exe>  --borderless  --load 0  --keep <pasta>
  name      nome que um clipe teria agora
  audio     o áudio sai contínuo?
      --seconds 10  --mic  --no-denoise
  chaos     ligar e desligar o gravador derruba ou vaza?
      --cycles 12  --gamesim <exe>  alterna monitor e janela
  count <vídeo> <x> <y>
      conta quadros pulados e duplicados; x y = canto da área cliente do gamesim no vídeo

  --verbose     mostra o log de depuração do nativo no stderr

Fallback de encoder: OCS_FORCE_MF=1 (pula NVENC), OCS_NO_HW_MFT=1 (força CPU).";

fn main() -> ExitCode {
    let mut args = Args::from_env();
    let Some(command) = args.positional() else {
        eprintln!("{HELP}");
        return ExitCode::from(2);
    };

    capture::set_logger(if args.flag("--verbose") { log_all } else { log_relevant });
    capture::enable_dpi_awareness();

    let result = match command.as_str() {
        "encode" => encode::run(args),
        "audio" => audio::run(args),
        "clip" => clip::run(args),
        "name" => clip::name(args),
        "chaos" => chaos::run(args),
        "count" => count(args),
        _ => Err(format!("comando desconhecido: {command}\n\n{HELP}")),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}

fn count(mut args: Args) -> Result<bool, String> {
    let file = args.positional().ok_or("falta o vídeo")?;
    let mut offset = || args.positional().and_then(|v| v.parse().ok()).ok_or("falta o x ou o y");
    let (x, y) = (offset()?, offset()?);
    args.finish()?;
    let frames = frames::count(Path::new(&file), x, y)?;
    let passed = frames.skipped == 0 && frames.duplicates == 0;
    frames.report(report::Report::new("count")).print(passed);
    Ok(passed)
}

fn log_relevant(level: LogLevel, text: &str) {
    if level != LogLevel::Debug {
        log_all(level, text);
    }
}

fn log_all(level: LogLevel, text: &str) {
    eprintln!("{level:?} {text}");
}
