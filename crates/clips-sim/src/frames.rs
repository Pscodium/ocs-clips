//! Lê o número que o gamesim desenha em cada quadro (16 quadrados de 24 px no canto da área cliente,
//! vermelho = 1) e conta quadros pulados e repetidos. Precisa do ffmpeg no PATH.

use std::{path::Path, process::Command};

use crate::report::Report;

const BITS: usize = 16;
const CELL: usize = 24;
const WIDTH: usize = BITS * CELL;
/// Salto maior que isto não é quadro perdido: é leitura errada.
const MAX_PLAUSIBLE_SKIP: usize = 600;
const FRAME_BYTES: usize = WIDTH * CELL * 3;

#[derive(Debug, Default)]
pub struct Frames {
    /// Posição no vídeo dos primeiros pulos: no começo, no keyframe ou espalhados?
    skipped_at: Vec<usize>,
    pub encoded: usize,
    /// Quadros que o jogo desenhou entre o primeiro e o último do vídeo.
    pub in_span: usize,
    pub duplicates: usize,
    /// Quadros do jogo que nunca chegaram ao vídeo.
    pub skipped: usize,
    pub max_consecutive_skipped: usize,
}

impl Frames {
    /// Portão do roadmap: até 0,5% dos quadros do jogo.
    pub fn skipped_within_goal(&self) -> bool {
        self.skipped as f64 <= self.in_span as f64 * 0.005
    }

    pub fn report(&self, report: Report) -> Report {
        report
            .value("encoded_frames", self.encoded)
            .value("game_frames_in_span", self.in_span)
            .value("duplicates", self.duplicates)
            .value("skipped", self.skipped)
            .text("skipped_at", format!("{:?}", self.skipped_at).replace(',', ""))
            .value("max_consecutive_skipped", self.max_consecutive_skipped)
    }
}

pub fn count(video: &Path, x: i32, y: i32) -> Result<Frames, String> {
    let output = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(video)
        // passthrough: um quadro lido por quadro do arquivo, sem o ffmpeg completar a cadência.
        .args(["-vf", &format!("crop={WIDTH}:{CELL}:{x}:{y}"), "-fps_mode", "passthrough"])
        .args(["-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
        .output()
        .map_err(|e| format!("ffmpeg não rodou: {e}"))?;
    if !output.status.success() {
        return Err(format!("ffmpeg falhou: {}", String::from_utf8_lossy(&output.stderr)));
    }

    let numbers: Vec<u16> = output.stdout.as_chunks::<FRAME_BYTES>().0.iter().map(read_number).collect();
    let mut frames = Frames { encoded: numbers.len(), ..Default::default() };
    for (index, pair) in numbers.windows(2).enumerate() {
        match usize::from(pair[1].wrapping_sub(pair[0])) {
            0 => frames.duplicates += 1,
            step => {
                if step > 1 && frames.skipped_at.len() < 20 {
                    frames.skipped_at.push(index + 1);
                }
                frames.skipped += step - 1;
                frames.max_consecutive_skipped = frames.max_consecutive_skipped.max(step - 1);
            }
        }
    }
    if frames.max_consecutive_skipped > MAX_PLAUSIBLE_SKIP {
        return Err("não deu para ler o número dos quadros: algo cobriu o canto do gamesim ou o x y está errado".into());
    }
    if let (Some(first), Some(last)) = (numbers.first(), numbers.last()) {
        frames.in_span = usize::from(last.wrapping_sub(*first)) + 1;
    }
    Ok(frames)
}

fn read_number(rgb: &[u8; FRAME_BYTES]) -> u16 {
    (0..BITS).fold(0, |number, bit| {
        let center = (CELL / 2 * WIDTH + bit * CELL + CELL / 2) * 3;
        let is_red = rgb[center] > 128 && rgb[center + 1] < 100;
        number | u16::from(is_red) << bit
    })
}
