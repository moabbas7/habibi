//! Audio types shared by capture, transcription and saving.

use serde::{Deserialize, Serialize};

/// The speech models and the saved audio all use 16 kHz mono.
pub const SAMPLE_RATE: u32 = 16_000;

/// Which of the two separate streams a piece of audio came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StreamKind {
    /// The microphone: the person using the app.
    You,
    /// System audio: everyone else in the call.
    Others,
}

impl StreamKind {
    pub fn label(self) -> &'static str {
        match self {
            StreamKind::You => "You",
            StreamKind::Others => "Others",
        }
    }

    pub fn file_stem(self) -> &'static str {
        match self {
            StreamKind::You => "you",
            StreamKind::Others => "others",
        }
    }

    pub const ALL: [StreamKind; 2] = [StreamKind::You, StreamKind::Others];
}

/// Average interleaved channels into mono.
pub fn downmix(interleaved: &[f32], channels: usize, out: &mut Vec<f32>) {
    if channels <= 1 {
        out.extend_from_slice(interleaved);
        return;
    }
    let scale = 1.0 / channels as f32;
    out.extend(
        interleaved
            .chunks_exact(channels)
            .map(|frame| frame.iter().sum::<f32>() * scale),
    );
}

/// Streaming sample-rate converter (windowed-sinc low-pass + interpolation).
///
/// Good enough for speech recognition, small, and with no state beyond a short
/// history buffer, so it can run inside an audio callback.
pub struct Resampler {
    ratio: f64, // input samples per output sample
    cutoff: f64,
    half_taps: usize,
    history: Vec<f32>,
    /// Position of the next output sample, in input samples, relative to `history[0]`.
    pos: f64,
    passthrough: bool,
}

impl Resampler {
    pub fn new(from_hz: u32, to_hz: u32) -> Self {
        let ratio = from_hz as f64 / to_hz as f64;
        // Cut off a little below the lower Nyquist frequency.
        let cutoff = 0.9 * (1.0f64).min(1.0 / ratio);
        let half_taps = 16;
        Self {
            ratio,
            cutoff,
            half_taps,
            history: vec![0.0; half_taps],
            pos: half_taps as f64,
            passthrough: from_hz == to_hz,
        }
    }

    /// Convert a block of mono input, appending the output to `out`.
    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        if self.passthrough {
            out.extend_from_slice(input);
            return;
        }
        self.history.extend_from_slice(input);
        let h = self.half_taps as isize;
        let scale = self.cutoff.min(1.0);
        while (self.pos as isize) + h < self.history.len() as isize {
            let centre = self.pos.floor() as isize;
            let frac = self.pos - centre as f64;
            let mut acc = 0.0f64;
            for k in (-h + 1)..=h {
                let idx = centre + k;
                if idx < 0 {
                    continue;
                }
                let x = k as f64 - frac;
                // Hann-windowed sinc.
                let w = 0.5 + 0.5 * (std::f64::consts::PI * x / h as f64).cos();
                acc += self.history[idx as usize] as f64 * sinc(x * scale) * scale * w;
            }
            out.push(acc as f32);
            self.pos += self.ratio;
        }
        // Keep only what future output samples still need.
        let keep_from = (self.pos.floor() as isize - h).max(0) as usize;
        if keep_from > 0 {
            self.history.drain(..keep_from);
            self.pos -= keep_from as f64;
        }
    }
}

fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-9 {
        1.0
    } else {
        let px = std::f64::consts::PI * x;
        px.sin() / px
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downmixes_stereo() {
        let mut out = vec![];
        downmix(&[1.0, 0.0, 0.5, 0.5], 2, &mut out);
        assert_eq!(out, vec![0.5, 0.5]);
    }

    #[test]
    fn resamples_48k_to_16k_keeping_a_tone() {
        let mut r = Resampler::new(48_000, 16_000);
        let tone: Vec<f32> = (0..48_000)
            .map(|i| (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 48_000.0).sin())
            .collect();
        let mut out = vec![];
        // Feed in uneven blocks, as a device would.
        for block in tone.chunks(997) {
            r.process(block, &mut out);
        }
        assert!((out.len() as i64 - 16_000).abs() < 40, "{}", out.len());
        // The tone survives with roughly its original level.
        let rms = (out[1000..15000].iter().map(|x| x * x).sum::<f32>() / 14000.0).sqrt();
        assert!((rms - 0.707).abs() < 0.05, "rms {rms}");
    }

    #[test]
    fn removes_frequencies_above_the_new_nyquist() {
        let mut r = Resampler::new(48_000, 16_000);
        // 12 kHz cannot be represented at 16 kHz and must be filtered out.
        let tone: Vec<f32> = (0..48_000)
            .map(|i| (2.0 * std::f32::consts::PI * 12_000.0 * i as f32 / 48_000.0).sin())
            .collect();
        let mut out = vec![];
        r.process(&tone, &mut out);
        let rms = (out[1000..15000].iter().map(|x| x * x).sum::<f32>() / 14000.0).sqrt();
        assert!(rms < 0.05, "rms {rms}");
    }

    #[test]
    fn handles_44_1k() {
        let mut r = Resampler::new(44_100, 16_000);
        let mut out = vec![];
        r.process(&vec![0.0; 44_100], &mut out);
        assert!((out.len() as i64 - 16_000).abs() < 40);
    }
}
