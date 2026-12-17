//! Som de "clipe salvo". Não entra nos clipes: a captura de áudio deixa o próprio app de fora.

use std::{f32::consts::TAU, sync::OnceLock};

use crate::platform;

const RATE: u32 = 48_000;
/// (frequência em Hz, duração em s)
const NOTES: [(f32, f32); 2] = [(880.0, 0.07), (1318.5, 0.16)];
const VOLUME: f32 = 0.18;

pub fn saved() {
    static WAV: OnceLock<Vec<u8>> = OnceLock::new();
    platform::play_wav(WAV.get_or_init(wav));
}

fn wav() -> Vec<u8> {
    let mut samples = Vec::new();
    for (frequency, seconds) in NOTES {
        let count = (RATE as f32 * seconds) as usize;
        samples.extend((0..count).flat_map(|i| {
            let t = i as f32 / RATE as f32;
            // Entrada e saída suaves, para não estalar.
            let envelope = (t / 0.005).min(1.0) * (1.0 - t / seconds);
            let sample = (t * frequency * TAU).sin() * envelope * VOLUME;
            ((sample * f32::from(i16::MAX)) as i16).to_le_bytes()
        }));
    }
    let size = samples.len() as u32;
    let mut wav = Vec::with_capacity(44 + samples.len());
    wav.extend(b"RIFF");
    wav.extend((36 + size).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes()); // PCM
    wav.extend(1u16.to_le_bytes()); // mono
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 2).to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(size.to_le_bytes());
    wav.extend(samples);
    wav
}
