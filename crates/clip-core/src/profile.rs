//! Qualidade, bitrate e cadência. Única fonte desses números.

use std::time::Duration;

/// Clipe e corte sempre começam em keyframe, então este é o erro máximo do início.
pub const KEYFRAME_INTERVAL: Duration = Duration::from_secs(2);

const MIN_BITRATE_BPS: u32 = 6_000_000;
const MAX_BITRATE_BPS: u32 = 80_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    High,
    Max,
}

impl Quality {
    fn bits_per_pixel(self) -> f64 {
        match self {
            Quality::High => 0.12,
            Quality::Max => 0.20,
        }
    }

    /// Bitrate médio pedido ao encoder. Em VBR, tela parada gasta muito menos.
    pub fn bitrate_bps(self, width: u32, height: u32, fps: u32) -> u32 {
        let pixels_per_second = f64::from(width) * f64::from(height) * f64::from(fps);
        ((pixels_per_second * self.bits_per_pixel()) as u32).clamp(MIN_BITRATE_BPS, MAX_BITRATE_BPS)
    }
}

/// Dobro do esperado para a duração, com folga para keyframes e picos do VBR. A folga também é o tempo
/// que um salvamento lento tem antes de o anel alcançar o que está sendo lido.
pub fn ring_capacity(bitrate_bps: u32, duration: Duration) -> u64 {
    const SLACK: u64 = 32 * 1024 * 1024;
    (f64::from(bitrate_bps) / 8.0 * duration.as_secs_f64() * 2.0) as u64 + SLACK
}
