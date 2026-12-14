//! Audio capture: the microphone ("You") and system audio ("Others") as two
//! separate streams, each converted to 16 kHz mono.
//!
//! macOS is implemented here. Windows (WASAPI loopback) and Linux (PipeWire /
//! PulseAudio monitor sources) are added later behind the same functions; until
//! then they report [`CaptureError::Unsupported`].

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use habibi_core::audio::{Resampler, SAMPLE_RATE, StreamKind, downmix};
use serde::Serialize;

pub mod file;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as platform;

#[cfg(not(target_os = "macos"))]
mod other;
#[cfg(not(target_os = "macos"))]
use other as platform;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    Granted,
    Denied,
    /// The user hasn't been asked yet: starting capture shows the system prompt.
    NotDetermined,
    /// Blocked by a device policy the user can't change.
    Restricted,
    /// The status can't be read on this system (capture may still work).
    Unknown,
}

#[derive(Debug, thiserror::Error)]
pub enum CaptureError {
    #[error("Audio capture isn't available on this platform yet.")]
    Unsupported,
    #[error("{0}")]
    Mic(String),
    #[error("{0}")]
    System(String),
}

/// Something the UI should tell the user about the capture.
#[derive(Debug, Clone, Serialize)]
pub struct CaptureNotice {
    pub stream: StreamKind,
    pub message: String,
    /// A System Settings pane to offer, if the fix is a permission.
    pub settings_url: Option<String>,
}

pub const MIC_SETTINGS_URL: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone";
pub const SYSTEM_AUDIO_SETTINGS_URL: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_AudioCapture";

pub fn mic_permission() -> Permission {
    platform::mic_permission()
}

/// Ask for microphone access if it hasn't been decided (shows the system prompt)
/// and return the outcome. Blocks until the user answers.
pub fn request_mic_permission() -> Permission {
    platform::request_mic_permission()
}

pub fn system_audio_permission() -> Permission {
    platform::system_audio_permission()
}

/// Called with 16 kHz mono chunks of about 100 ms. Must not block.
pub type Sink = Arc<dyn Fn(StreamKind, Vec<f32>) + Send + Sync>;

/// Counters the app polls to spot problems that macOS does not report as errors.
#[derive(Default)]
pub struct CaptureStats {
    pub mic_samples: AtomicU64,
    pub system_samples: AtomicU64,
    /// System audio that wasn't pure digital silence. A denied tap delivers zeros only.
    pub system_signal_seen: AtomicBool,
    pub mic_signal_seen: AtomicBool,
}

/// Running capture. Dropping it (or [`Capture::stop`]) stops both streams.
pub struct Capture {
    inner: platform::Running,
    pub stats: Arc<CaptureStats>,
    /// Streams that could not start, or problems found at start.
    pub notices: Vec<CaptureNotice>,
}

impl Capture {
    /// Start the microphone and system audio. Succeeds if at least one stream
    /// started; problems with the other are listed in `notices`.
    pub fn start(sink: Sink) -> Result<Self, CaptureError> {
        let stats = Arc::new(CaptureStats::default());
        let (inner, notices) = platform::start(sink, stats.clone())?;
        Ok(Self {
            inner,
            stats,
            notices,
        })
    }

    pub fn stop(self) {
        self.inner.stop();
    }

    pub fn mic_running(&self) -> bool {
        self.inner.mic_running()
    }

    pub fn system_running(&self) -> bool {
        self.inner.system_running()
    }
}

/// Converts device audio (any rate, any channel count) into 100 ms chunks of
/// 16 kHz mono for one stream, and keeps the stats.
pub(crate) struct Converter {
    kind: StreamKind,
    channels: usize,
    resampler: Resampler,
    mono: Vec<f32>,
    out: Vec<f32>,
    sink: Sink,
    stats: Arc<CaptureStats>,
}

const CHUNK: usize = SAMPLE_RATE as usize / 10;

impl Converter {
    pub(crate) fn new(
        kind: StreamKind,
        rate: u32,
        channels: usize,
        sink: Sink,
        stats: Arc<CaptureStats>,
    ) -> Self {
        Self {
            kind,
            channels: channels.max(1),
            resampler: Resampler::new(rate, SAMPLE_RATE),
            mono: Vec::with_capacity(4096),
            out: Vec::with_capacity(CHUNK * 2),
            sink,
            stats,
        }
    }

    pub(crate) fn push(&mut self, interleaved: &[f32]) {
        self.mono.clear();
        downmix(interleaved, self.channels, &mut self.mono);
        if self.mono.iter().any(|&s| s != 0.0) {
            let flag = match self.kind {
                StreamKind::You => &self.stats.mic_signal_seen,
                StreamKind::Others => &self.stats.system_signal_seen,
            };
            flag.store(true, Ordering::Relaxed);
        }
        let counter = match self.kind {
            StreamKind::You => &self.stats.mic_samples,
            StreamKind::Others => &self.stats.system_samples,
        };
        counter.fetch_add(self.mono.len() as u64, Ordering::Relaxed);
        self.resampler.process(&self.mono, &mut self.out);
        while self.out.len() >= CHUNK {
            let chunk: Vec<f32> = self.out.drain(..CHUNK).collect();
            (self.sink)(self.kind, chunk);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn converter_makes_100ms_mono_chunks_at_16k() {
        let got: Arc<Mutex<Vec<(StreamKind, usize)>>> = Arc::default();
        let g = got.clone();
        let sink: Sink = Arc::new(move |k, v| g.lock().unwrap().push((k, v.len())));
        let stats = Arc::new(CaptureStats::default());
        let mut c = Converter::new(StreamKind::Others, 48_000, 2, sink, stats.clone());
        // One second of stereo 48 kHz in device-sized blocks.
        for _ in 0..(48_000 / 480) {
            c.push(&[0.0f32; 960]);
        }
        let got = got.lock().unwrap();
        assert!(got.len() >= 9 && got.len() <= 10, "{}", got.len());
        assert!(
            got.iter()
                .all(|&(k, n)| k == StreamKind::Others && n == 1600)
        );
        assert_eq!(stats.system_samples.load(Ordering::Relaxed), 48_000);
        // Only zeros: looks like a denied tap.
        assert!(!stats.system_signal_seen.load(Ordering::Relaxed));
    }
}
