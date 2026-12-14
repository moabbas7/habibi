//! Live transcription: voice activity detection per stream, then one shared
//! speech-recognition worker.
//!
//! Parakeet is not a streaming model, so text appears in two steps:
//! - while someone is speaking, the speech so far is re-decoded about every
//!   2 s and shown as an *interim* line;
//! - when they pause (or after 15 s of continuous speech) the segment is
//!   decoded once more and the line becomes *final*.
//!
//! Interim decodes are skipped whenever the worker is busy, so a slow machine
//! only loses interim updates, never final text.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::thread::JoinHandle;

use serde::Serialize;

use crate::audio::{SAMPLE_RATE, StreamKind};
use crate::engine::SpeechEngine;

/// One line of transcript.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Segment {
    /// Interim and final versions of the same utterance share an id.
    pub id: u64,
    pub stream: StreamKind,
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    pub is_final: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum PipelineEvent {
    Segment(Segment),
    Error { message: String },
}

#[derive(Debug, Clone)]
pub struct PipelineConfig {
    pub vad_threshold: f32,
    pub min_silence_s: f32,
    pub min_speech_s: f32,
    pub max_speech_s: f32,
    /// How often to show an interim line while someone is speaking (0 = never).
    pub interim_every_s: f32,
}

impl Default for PipelineConfig {
    fn default() -> Self {
        Self {
            vad_threshold: 0.5,
            min_silence_s: 0.5,
            min_speech_s: 0.25,
            max_speech_s: 15.0,
            interim_every_s: 2.0,
        }
    }
}

const VAD_WINDOW: usize = 512; // Silero's window at 16 kHz
const PREROLL: usize = SAMPLE_RATE as usize * 3 / 10; // 0.3 s kept before speech starts

enum Job {
    Decode {
        id: u64,
        stream: StreamKind,
        start: u64,
        samples: Vec<f32>,
        is_final: bool,
    },
}

/// Voice activity detection for one stream.
struct StreamVad {
    kind: StreamKind,
    vad: sherpa_onnx::VoiceActivityDetector,
    pending: Vec<f32>, // samples not yet a whole VAD window
    fed: u64,          // samples given to the VAD so far
    /// Our own copy of the speech in progress, for interim decodes.
    speech: Vec<f32>,
    speech_start: u64,
    recent: Vec<f32>, // the last PREROLL samples, to start `speech` with
    in_speech: bool,
    since_interim: usize,
    utterance: u64,
}

pub struct Transcriber {
    vads: Vec<StreamVad>,
    jobs: Option<SyncSender<Job>>,
    worker: Option<JoinHandle<()>>,
    busy: Arc<AtomicBool>,
    next_id: Arc<AtomicU64>,
    config: PipelineConfig,
}

impl Transcriber {
    /// Start the worker. `on_event` is called from the worker thread.
    pub fn start(
        engine: Arc<dyn SpeechEngine>,
        vad_model: &Path,
        config: PipelineConfig,
        on_event: impl Fn(PipelineEvent) + Send + 'static,
    ) -> Result<Self, crate::engine::EngineError> {
        let vad_path = vad_model.join("silero_vad.onnx");
        if !vad_path.exists() {
            return Err(crate::engine::EngineError::Missing(
                vad_path.display().to_string(),
            ));
        }
        let mut vads = Vec::new();
        let next_id = Arc::new(AtomicU64::new(1));
        for kind in StreamKind::ALL {
            let mut vc = sherpa_onnx::VadModelConfig::default();
            vc.silero_vad.model = Some(vad_path.to_string_lossy().into_owned());
            vc.silero_vad.threshold = config.vad_threshold;
            vc.silero_vad.min_silence_duration = config.min_silence_s;
            vc.silero_vad.min_speech_duration = config.min_speech_s;
            vc.silero_vad.max_speech_duration = config.max_speech_s;
            vc.silero_vad.window_size = VAD_WINDOW as i32;
            vc.sample_rate = SAMPLE_RATE as i32;
            vc.num_threads = 1;
            vc.provider = Some("cpu".into());
            let vad = sherpa_onnx::VoiceActivityDetector::create(&vc, 60.0)
                .ok_or_else(|| crate::engine::EngineError::Load(vad_path.display().to_string()))?;
            vads.push(StreamVad {
                kind,
                vad,
                pending: Vec::with_capacity(VAD_WINDOW * 4),
                fed: 0,
                speech: Vec::new(),
                speech_start: 0,
                recent: Vec::with_capacity(PREROLL),
                in_speech: false,
                since_interim: 0,
                utterance: next_id.fetch_add(1, Ordering::SeqCst),
            });
        }

        // A short queue: if transcription falls behind, interim jobs are dropped
        // at the sender; final jobs wait.
        let (tx, rx) = sync_channel::<Job>(8);
        let busy = Arc::new(AtomicBool::new(false));
        let worker = {
            let busy = busy.clone();
            std::thread::Builder::new()
                .name("habibi-asr".into())
                .spawn(move || worker_loop(engine, rx, busy, on_event))
                .map_err(|e| crate::engine::EngineError::Load(e.to_string()))?
        };
        Ok(Self {
            vads,
            jobs: Some(tx),
            worker: Some(worker),
            busy,
            next_id,
            config,
        })
    }

    /// Feed 16 kHz mono audio from one stream. Cheap: runs the VAD only.
    pub fn push(&mut self, stream: StreamKind, samples: &[f32]) {
        let interim_every = (self.config.interim_every_s * SAMPLE_RATE as f32) as usize;
        let Some(jobs) = self.jobs.clone() else {
            return;
        };
        let busy = self.busy.clone();
        let next_id = self.next_id.clone();
        let v = self
            .vads
            .iter_mut()
            .find(|v| v.kind == stream)
            .expect("both streams have a VAD");
        v.pending.extend_from_slice(samples);
        let whole = v.pending.len() / VAD_WINDOW * VAD_WINDOW;
        if whole == 0 {
            return;
        }
        let block: Vec<f32> = v.pending.drain(..whole).collect();
        for window in block.as_chunks::<VAD_WINDOW>().0 {
            v.vad.accept_waveform(window);
            v.fed += VAD_WINDOW as u64;
            v.track(window, interim_every, &jobs, &busy);
            v.drain_segments(&jobs, &next_id);
        }
    }

    /// Flush the last speech, wait for every queued segment, stop the worker.
    pub fn finish(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        if let Some(jobs) = self.jobs.clone() {
            for v in &mut self.vads {
                v.vad.flush();
                v.drain_segments(&jobs, &self.next_id);
            }
        }
        self.jobs = None; // closes the channel, so the worker exits when done
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

impl Drop for Transcriber {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl StreamVad {
    /// Keep our copy of the speech in progress, and queue an interim decode now and then.
    fn track(
        &mut self,
        window: &[f32],
        interim_every: usize,
        jobs: &SyncSender<Job>,
        busy: &AtomicBool,
    ) {
        let detected = self.vad.detected();
        if detected && !self.in_speech {
            self.in_speech = true;
            self.speech.clear();
            self.speech.extend_from_slice(&self.recent);
            self.speech_start = self.fed - (window.len() + self.recent.len()) as u64;
            self.since_interim = 0;
        }
        if self.in_speech {
            self.speech.extend_from_slice(window);
            self.since_interim += window.len();
            if interim_every > 0
                && self.since_interim >= interim_every
                && !busy.load(Ordering::SeqCst)
            {
                self.since_interim = 0;
                // Dropped if the queue is full: interim lines are best-effort.
                match jobs.try_send(Job::Decode {
                    id: self.utterance,
                    stream: self.kind,
                    start: self.speech_start,
                    samples: self.speech.clone(),
                    is_final: false,
                }) {
                    Ok(()) | Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => {}
                }
            }
        }
        if !detected {
            self.in_speech = false;
        }
        self.recent.extend_from_slice(window);
        if self.recent.len() > PREROLL {
            let extra = self.recent.len() - PREROLL;
            self.recent.drain(..extra);
        }
    }

    /// Send every completed speech segment for a final decode.
    fn drain_segments(&mut self, jobs: &SyncSender<Job>, next_id: &AtomicU64) {
        while let Some(seg) = self.vad.front() {
            let samples = seg.samples().to_vec();
            let start = seg.start().max(0) as u64;
            drop(seg);
            self.vad.pop();
            // Blocking send: final text must never be dropped.
            let _ = jobs.send(Job::Decode {
                id: self.utterance,
                stream: self.kind,
                start,
                samples,
                is_final: true,
            });
            self.utterance = next_id.fetch_add(1, Ordering::SeqCst);
            // A segment cut at the 15 s cap may continue: restart our copy from here.
            self.speech.clear();
            self.speech_start = self.fed;
            self.since_interim = 0;
        }
    }
}

fn worker_loop(
    engine: Arc<dyn SpeechEngine>,
    rx: Receiver<Job>,
    busy: Arc<AtomicBool>,
    on_event: impl Fn(PipelineEvent),
) {
    // Interim lines that arrive after their final line are stale: skip them.
    let mut finished = std::collections::HashSet::new();
    while let Ok(job) = rx.recv() {
        let Job::Decode {
            id,
            stream,
            start,
            samples,
            is_final,
        } = job;
        if !is_final && finished.contains(&id) {
            continue;
        }
        busy.store(true, Ordering::SeqCst);
        let result = engine.transcribe(&samples);
        busy.store(false, Ordering::SeqCst);
        let ms = |s: u64| s * 1000 / SAMPLE_RATE as u64;
        match result {
            Ok(text) => {
                if is_final {
                    finished.insert(id);
                }
                // An empty final still goes out, so the UI can drop its interim line.
                if text.is_empty() && !is_final {
                    continue;
                }
                on_event(PipelineEvent::Segment(Segment {
                    id,
                    stream,
                    start_ms: ms(start),
                    end_ms: ms(start + samples.len() as u64),
                    text,
                    is_final,
                }));
            }
            Err(e) => on_event(PipelineEvent::Error {
                message: e.to_string(),
            }),
        }
    }
}

/// Word error rate between a reference and a hypothesis, after lower-casing
/// and removing punctuation. Used by tests.
pub fn word_error_rate(reference: &str, hypothesis: &str) -> f64 {
    let norm = |s: &str| -> Vec<String> {
        s.to_lowercase()
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '\'' {
                    c
                } else {
                    ' '
                }
            })
            .collect::<String>()
            .split_whitespace()
            .map(str::to_string)
            .collect()
    };
    let r = norm(reference);
    let h = norm(hypothesis);
    if r.is_empty() {
        return if h.is_empty() { 0.0 } else { 1.0 };
    }
    let mut prev: Vec<usize> = (0..=h.len()).collect();
    for i in 1..=r.len() {
        let mut cur = vec![i; h.len() + 1];
        for j in 1..=h.len() {
            let sub = prev[j - 1] + usize::from(r[i - 1] != h[j - 1]);
            cur[j] = sub.min(prev[j] + 1).min(cur[j - 1] + 1);
        }
        prev = cur;
    }
    prev[h.len()] as f64 / r.len() as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wer_basics() {
        assert_eq!(word_error_rate("a b c", "a b c"), 0.0);
        assert!((word_error_rate("a b c d", "a x c") - 0.5).abs() < 1e-9);
        assert_eq!(word_error_rate("Hello, world.", "hello world"), 0.0);
    }
}
