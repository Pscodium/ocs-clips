//! Índice do que está no buffer: posição do vídeo no anel e o áudio inteiro em RAM (~1 MB por minuto).

use std::{collections::VecDeque, time::Duration};

use capture_sys::AudioTrack;

use crate::ring::{RingReader, Span};

#[derive(Clone, Copy, Debug)]
pub struct VideoSample {
    pub span: Span,
    pub pts_us: i64,
    pub keyframe: bool,
}

#[derive(Clone, Debug)]
pub struct AudioSample {
    pub track: AudioTrack,
    pub data: Box<[u8]>,
    pub pts_us: i64,
}

/// Trecho pronto para virar clipe. Começa em keyframe e nunca está vazio.
pub struct Snapshot {
    pub video: Vec<VideoSample>,
    pub audio: Vec<AudioSample>,
    pub start_us: i64,
    /// Até onde vale o último quadro. Com a tela parada é o instante do pedido, não o último quadro:
    /// senão o clipe terminaria até 2 s antes, cortando o áudio.
    pub end_us: i64,
}

#[derive(Default)]
pub struct Timeline {
    video: VecDeque<VideoSample>,
    audio: VecDeque<AudioSample>,
}

impl Timeline {
    pub fn push_video(&mut self, sample: VideoSample, keep: Duration, ring: &RingReader) {
        if self.video.is_empty() && !sample.keyframe {
            return; // sem keyframe antes, ninguém decodifica
        }
        self.video.push_back(sample);
        if sample.keyframe {
            self.discard(self.start_index(sample.pts_us - keep.as_micros() as i64));
        }
        // Bitrate acima do previsto: o anel alcançou o começo do índice.
        if self.video.front().is_some_and(|s| !ring.is_intact(s.span)) {
            let start = self.video.iter().position(|s| s.keyframe && ring.is_intact(s.span));
            self.discard(start.unwrap_or(self.video.len()));
        }
    }

    /// Antes do primeiro quadro o áudio não serve para nada, e acumularia se o vídeo não viesse.
    pub fn push_audio(&mut self, sample: AudioSample) {
        if self.video.is_empty() {
            self.audio.clear();
        }
        self.audio.push_back(sample);
    }

    pub fn clear(&mut self) {
        self.video.clear();
        self.audio.clear();
    }

    /// Os últimos `duration` até `at_us`, esticados até o keyframe anterior.
    pub fn snapshot(&self, at_us: i64, duration: Duration) -> Option<Snapshot> {
        let end = self.video.partition_point(|s| s.pts_us <= at_us);
        let start = self.start_index(at_us - duration.as_micros() as i64).min(end);
        let video: Vec<_> = self.video.range(start..end).copied().collect();
        let start_us = video.first()?.pts_us;
        let last = self.audio.partition_point(|s| s.pts_us < at_us);
        let first = self.audio_covering(start_us).min(last);
        Some(Snapshot {
            video,
            audio: whole_tracks(self.audio.range(first..last).cloned().collect()),
            start_us,
            // Pedido no instante do primeiro quadro ainda precisa durar alguma coisa.
            end_us: at_us.max(start_us + 1000),
        })
    }

    /// Último keyframe até `cutoff_us`, ou o primeiro do buffer.
    fn start_index(&self, cutoff_us: i64) -> usize {
        let end = self.video.partition_point(|s| s.pts_us <= cutoff_us);
        self.video.range(..end).rposition(|s| s.keyframe).unwrap_or(0)
    }

    /// O pacote que já tocava em `us`: começa até 10 ms antes. As faixas do mesmo instante vão juntas.
    fn audio_covering(&self, us: i64) -> usize {
        let end = self.audio.partition_point(|s| s.pts_us <= us);
        end.checked_sub(1).map_or(0, |last| {
            let pts_us = self.audio[last].pts_us;
            self.audio.partition_point(|s| s.pts_us < pts_us)
        })
    }

    fn discard(&mut self, video: usize) {
        self.video.drain(..video);
        if let Some(first) = self.video.front() {
            self.audio.drain(..self.audio_covering(first.pts_us));
        }
    }
}

/// Se o microfone foi ligado ou desligado no meio do trecho, as faixas separadas teriam buracos: fica só
/// a mixagem, que é contínua.
fn whole_tracks(mut audio: Vec<AudioSample>) -> Vec<AudioSample> {
    let count = |track| audio.iter().filter(|s| s.track == track).count();
    let mix = count(AudioTrack::Mix);
    if count(AudioTrack::Apps) != mix || count(AudioTrack::Mic) != mix {
        audio.retain(|s| s.track == AudioTrack::Mix);
    }
    audio
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ring::Ring;

    #[test]
    fn keeps_and_cuts_on_keyframes() {
        const SECOND: i64 = 1_000_000;
        let mut ring = Ring::create(1000).unwrap();
        let mut timeline = Timeline::default();
        // Quadro a cada 1 s, keyframe nos pares; o buffer guarda 4 s.
        for t in 1..=12 {
            let span = ring.write(&[t as u8; 10]).unwrap();
            timeline.push_audio(AudioSample { track: AudioTrack::Mix, data: Box::new([0]), pts_us: t * SECOND });
            let sample = VideoSample { span, pts_us: t * SECOND, keyframe: t % 2 == 0 };
            timeline.push_video(sample, Duration::from_secs(4), ring.reader());
        }
        assert_eq!(timeline.video.front().unwrap().pts_us, 8 * SECOND);

        let clip = timeline.snapshot(11 * SECOND + 500, Duration::from_secs(1)).unwrap();
        assert_eq!((clip.start_us, clip.end_us), (10 * SECOND, 11 * SECOND + 500));
        assert_eq!((clip.video.len(), clip.audio.len()), (2, 2));

        // O anel alcançou o índice: descarta até um keyframe ainda inteiro.
        let span = ring.write(&[0; 900]).unwrap();
        let sample = VideoSample { span, pts_us: 13 * SECOND, keyframe: false };
        timeline.push_video(sample, Duration::from_secs(4), ring.reader());
        assert!(timeline.video.front().is_none_or(|s| s.keyframe && ring.reader().is_intact(s.span)));
    }
}
