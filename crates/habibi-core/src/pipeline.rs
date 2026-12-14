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
//! only loses interim updates, never final text. Whisper models get no interim
//! lines at all (they always process a 30 s window) and longer segments.
//!
//! The worker can also change model during a meeting:
//! - **detection:** it starts with the language detector, holds the first few
//!   seconds of final speech, picks the language, then loads that model and
//!   transcribes what it held;
//! - **switching:** when the user picks another language, it loads the new
//!   model for the rest of the meeting.
//!
//! In both cases the worker lets go of the old model before the new one loads,
//! so only one is ever resident.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use serde::Serialize;

use crate::audio::{SAMPLE_RATE, StreamKind};
use crate::engine::{EngineError, SpeechEngine};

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
    Error {
        message: String,
    },
    /// The meeting language changed: detected automatically, or chosen by the user.
    Language {
        id: String,
        detected: bool,
    },
}

/// What to load when the language is detected or chosen during a meeting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A language code from the detector, such as "ar".
    Detected(String),
    /// A meeting language id the user picked, such as "ar-eg".
    Chosen(String),
}

/// Loads the model for a target (through the `ModelSlot`) and returns the
/// meeting language id with the engine.
pub type Resolver =
    Arc<dyn Fn(Target) -> Result<(String, Arc<dyn SpeechEngine>), EngineError> + Send + Sync>;

/// Lets a running transcriber change language.
pub struct Routing {
    pub resolver: Resolver,
    /// Codes the detector chooses between.
    pub detect_candidates: Vec<String>,
    /// Seconds of speech to hold before detecting.
    pub detect_after_s: f32,
}

/// Asks a running transcriber to switch to another language.
#[derive(Clone, Default)]
pub struct LanguageSwitch(Arc<Mutex<Option<String>>>);

impl LanguageSwitch {
    pub fn request(&self, language_id: &str) {
        *self.0.lock().unwrap() = Some(language_id.to_string());
    }
    fn take(&self) -> Option<String> {
        self.0.lock().unwrap().take()
    }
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

impl PipelineConfig {
    /// Whisper: segments of up to 25 s (research: feed it 10–30 s, never single
    /// short utterances) and no interim lines.
    pub fn for_whisper() -> Self {
        Self {
            min_silence_s: 0.6,
            max_speech_s: 25.0,
            interim_every_s: 0.0,
            ..Self::default()
        }
    }

    /// Automatic detection: the model is not known yet, so take a middle way.
    pub fn for_detection() -> Self {
        Self {
            max_speech_s: 20.0,
            ..Self::default()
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
    switch: LanguageSwitch,
    /// Set by `cancel`: the worker skips whatever is still queued.
    stop: Arc<AtomicBool>,
}

impl Transcriber {
    /// Start the worker with a fixed engine. `on_event` is called from the worker thread.
    pub fn start(
        engine: Arc<dyn SpeechEngine>,
        vad_model: &Path,
        config: PipelineConfig,
        on_event: impl Fn(PipelineEvent) + Send + 'static,
    ) -> Result<Self, crate::engine::EngineError> {
        Self::start_with(engine, None, vad_model, config, on_event)
    }

    /// Start the worker with routing, so the language can change during the
    /// meeting. If `engine` is a language detector, detection runs first.
    pub fn start_with(
        engine: Arc<dyn SpeechEngine>,
        routing: Option<Routing>,
        vad_model: &Path,
        config: PipelineConfig,
        on_event: impl Fn(PipelineEvent) + Send + 'static,
    ) -> Result<Self, crate::engine::EngineError> {
        if engine.detector().is_some() && routing.is_none() {
            return Err(EngineError::Load(
                "language detection needs a resolver".into(),
            ));
        }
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
        let switch = LanguageSwitch::default();
        let stop = Arc::new(AtomicBool::new(false));
        let worker = {
            let worker = Worker {
                stop: stop.clone(),
                engine: Some(engine),
                routing,
                held: Vec::new(),
                held_samples: 0,
                finished: std::collections::HashSet::new(),
                busy: busy.clone(),
                switch: switch.clone(),
                warned_no_engine: false,
                on_event,
            };
            std::thread::Builder::new()
                .name("habibi-asr".into())
                .spawn(move || worker.run(rx))
                .map_err(|e| crate::engine::EngineError::Load(e.to_string()))?
        };
        Ok(Self {
            vads,
            jobs: Some(tx),
            worker: Some(worker),
            busy,
            next_id,
            config,
            switch,
            stop,
        })
    }

    /// A handle for switching language while the transcriber runs.
    pub fn switch(&self) -> LanguageSwitch {
        self.switch.clone()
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

    /// Stop without transcribing what is still queued, and wait for the
    /// worker to let go of its model.
    pub fn cancel(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.jobs = None;
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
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

struct Decode {
    id: u64,
    stream: StreamKind,
    start: u64,
    samples: Vec<f32>,
    is_final: bool,
}

struct Worker<F: Fn(PipelineEvent)> {
    stop: Arc<AtomicBool>,
    /// The loaded engine; the language detector while detecting; None after a
    /// failed load.
    engine: Option<Arc<dyn SpeechEngine>>,
    routing: Option<Routing>,
    /// Final segments held while detecting.
    held: Vec<Decode>,
    held_samples: usize,
    /// Interim lines that arrive after their final line are stale: skip them.
    finished: std::collections::HashSet<u64>,
    busy: Arc<AtomicBool>,
    switch: LanguageSwitch,
    warned_no_engine: bool,
    on_event: F,
}

impl<F: Fn(PipelineEvent)> Worker<F> {
    fn run(mut self, rx: Receiver<Job>) {
        loop {
            // Wake now and then even without speech, so a language switch
            // loads straight away rather than at the next segment.
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(Job::Decode {
                    id,
                    stream,
                    start,
                    samples,
                    is_final,
                }) => {
                    self.apply_switch();
                    self.handle(Decode {
                        id,
                        stream,
                        start,
                        samples,
                        is_final,
                    });
                }
                Err(RecvTimeoutError::Timeout) => self.apply_switch(),
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        self.apply_switch();
        // The meeting ended before enough speech to detect: decide on what there is.
        if self.detecting() && !self.held.is_empty() {
            self.detect_now();
        }
    }

    fn detecting(&self) -> bool {
        self.engine.as_ref().is_some_and(|e| e.detector().is_some())
    }

    fn handle(&mut self, job: Decode) {
        if self.detecting() {
            if job.is_final {
                self.held_samples += job.samples.len();
                self.held.push(job);
                let after = self.routing.as_ref().map_or(0.0, |r| r.detect_after_s);
                if self.held_samples as f32 >= after * SAMPLE_RATE as f32 {
                    self.detect_now();
                }
            }
            return;
        }
        self.decode(job);
    }

    /// Detect the language from the held speech, load its model, and transcribe
    /// what was held.
    fn detect_now(&mut self) {
        let Some(routing) = self.routing.as_ref() else {
            return;
        };
        let samples: Vec<f32> = self
            .held
            .iter()
            .flat_map(|j| j.samples.iter().copied())
            .take(SAMPLE_RATE as usize * 30)
            .collect();
        let candidates: Vec<&str> = routing
            .detect_candidates
            .iter()
            .map(String::as_str)
            .collect();
        self.busy.store(true, Ordering::SeqCst);
        let detected = self
            .engine
            .as_ref()
            .and_then(|e| e.detector().map(|d| d.detect(&samples, &candidates)));
        self.busy.store(false, Ordering::SeqCst);
        let code = match detected {
            Some(Ok(code)) => code,
            Some(Err(e)) => {
                (self.on_event)(PipelineEvent::Error {
                    message: format!(
                        "The language could not be detected ({e}). Choose it with Change language."
                    ),
                });
                // Keep the held speech: a switch will transcribe it.
                return;
            }
            None => return,
        };
        self.load(Target::Detected(code));
    }

    fn apply_switch(&mut self) {
        if let Some(id) = self.switch.take() {
            self.load(Target::Chosen(id));
        }
    }

    /// Drop the current engine, then load the target's, then transcribe any
    /// held speech with it.
    fn load(&mut self, target: Target) {
        let Some(routing) = self.routing.as_ref() else {
            return;
        };
        let detected = matches!(target, Target::Detected(_));
        // Our reference goes first, so the slot can free the old model before
        // it allocates the new one.
        self.engine = None;
        self.busy.store(true, Ordering::SeqCst);
        let loaded = (routing.resolver)(target);
        self.busy.store(false, Ordering::SeqCst);
        match loaded {
            Ok((id, engine)) => {
                self.engine = Some(engine);
                self.warned_no_engine = false;
                (self.on_event)(PipelineEvent::Language { id, detected });
            }
            Err(e) => {
                (self.on_event)(PipelineEvent::Error {
                    message: e.to_string(),
                });
                return;
            }
        }
        self.held_samples = 0;
        for job in std::mem::take(&mut self.held) {
            self.decode(job);
        }
    }

    fn decode(&mut self, job: Decode) {
        if self.stop.load(Ordering::SeqCst) {
            return;
        }
        let Some(engine) = self.engine.clone() else {
            if job.is_final && !self.warned_no_engine {
                self.warned_no_engine = true;
                (self.on_event)(PipelineEvent::Error {
                    message: "No speech model is loaded, so this part of the meeting is not being transcribed. The audio is still being saved.".into(),
                });
            }
            return;
        };
        if !job.is_final && (!engine.interim() || self.finished.contains(&job.id)) {
            return;
        }
        self.busy.store(true, Ordering::SeqCst);
        let result = engine.transcribe(&job.samples);
        self.busy.store(false, Ordering::SeqCst);
        let ms = |s: u64| s * 1000 / SAMPLE_RATE as u64;
        match result {
            Ok(text) => {
                if job.is_final {
                    self.finished.insert(job.id);
                }
                // An empty final still goes out, so the UI can drop its interim line.
                if text.is_empty() && !job.is_final {
                    return;
                }
                (self.on_event)(PipelineEvent::Segment(Segment {
                    id: job.id,
                    stream: job.stream,
                    start_ms: ms(job.start),
                    end_ms: ms(job.start + job.samples.len() as u64),
                    text,
                    is_final: job.is_final,
                }));
            }
            Err(e) => (self.on_event)(PipelineEvent::Error {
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
    use crate::engine::LanguageDetector;
    use std::sync::Weak;

    /// Writes "<model>:<seconds>" so tests can see which engine decoded what.
    struct Echo(String);
    impl SpeechEngine for Echo {
        fn model_id(&self) -> &str {
            &self.0
        }
        fn transcribe(&self, s: &[f32]) -> Result<String, EngineError> {
            Ok(format!("{}:{}", self.0, s.len() / SAMPLE_RATE as usize))
        }
    }

    struct Detector(String);
    impl LanguageDetector for Detector {
        fn detect(&self, s: &[f32], candidates: &[&str]) -> Result<String, EngineError> {
            assert!(s.len() >= 4 * SAMPLE_RATE as usize, "detected too early");
            assert_eq!(candidates, ["en", "ar", "hi"]);
            Ok(self.0.clone())
        }
    }
    impl SpeechEngine for Detector {
        fn model_id(&self) -> &str {
            "detector"
        }
        fn transcribe(&self, _: &[f32]) -> Result<String, EngineError> {
            panic!("the detector must never transcribe")
        }
        fn detector(&self) -> Option<&dyn LanguageDetector> {
            Some(self)
        }
    }

    fn job(id: u64, seconds: usize, is_final: bool) -> Job {
        Job::Decode {
            id,
            stream: StreamKind::Others,
            start: 0,
            samples: vec![0.0; seconds * SAMPLE_RATE as usize],
            is_final,
        }
    }

    #[test]
    fn detects_then_switches_with_one_model_at_a_time() {
        let detector: Arc<dyn SpeechEngine> = Arc::new(Detector("ar".into()));
        // The last engine handed out, to check it is gone before the next load.
        let previous: Arc<Mutex<Weak<dyn SpeechEngine>>> =
            Arc::new(Mutex::new(Arc::downgrade(&detector)));
        let prev = previous.clone();
        let resolver: Resolver = Arc::new(move |target| {
            assert!(
                prev.lock().unwrap().upgrade().is_none(),
                "previous model still resident while loading {target:?}"
            );
            let (lang, model) = match target {
                Target::Detected(code) => {
                    assert_eq!(code, "ar");
                    ("ar-eg".to_string(), "dialects")
                }
                Target::Chosen(id) => (id.clone(), "indic"),
            };
            let engine: Arc<dyn SpeechEngine> = Arc::new(Echo(model.into()));
            *prev.lock().unwrap() = Arc::downgrade(&engine);
            Ok((lang, engine))
        });
        let events: Arc<Mutex<Vec<PipelineEvent>>> = Arc::default();
        let ev = events.clone();
        let switch = LanguageSwitch::default();
        let worker = Worker {
            stop: Arc::new(AtomicBool::new(false)),
            engine: Some(detector),
            routing: Some(Routing {
                resolver,
                detect_candidates: vec!["en".into(), "ar".into(), "hi".into()],
                detect_after_s: 4.0,
            }),
            held: vec![],
            held_samples: 0,
            finished: Default::default(),
            busy: Arc::new(AtomicBool::new(false)),
            switch: switch.clone(),
            warned_no_engine: false,
            on_event: move |e| ev.lock().unwrap().push(e),
        };
        let (tx, rx) = sync_channel(8);
        let t = std::thread::spawn(move || worker.run(rx));
        tx.send(job(1, 1, false)).unwrap(); // interim while detecting: ignored
        tx.send(job(1, 2, true)).unwrap(); // held
        tx.send(job(2, 3, true)).unwrap(); // 5 s held: detect, load, decode both
        // Wait for the hand-off before switching.
        let seen = |n: usize| {
            for _ in 0..200 {
                if events.lock().unwrap().len() >= n {
                    return;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            panic!("timed out: {:?}", events.lock().unwrap());
        };
        seen(3);
        switch.request("hi");
        seen(4); // the switch loads without waiting for speech
        tx.send(job(3, 6, true)).unwrap();
        tx.send(job(4, 1, false)).unwrap(); // Echo allows interim lines
        drop(tx);
        t.join().unwrap();

        let got: Vec<String> = events
            .lock()
            .unwrap()
            .iter()
            .map(|e| match e {
                PipelineEvent::Segment(s) => {
                    format!("{}{}", s.text, if s.is_final { "" } else { "?" })
                }
                PipelineEvent::Language { id, detected } => format!("lang {id} {detected}"),
                PipelineEvent::Error { message } => format!("error {message}"),
            })
            .collect();
        assert_eq!(
            got,
            [
                "lang ar-eg true",
                "dialects:2",
                "dialects:3",
                "lang hi false",
                "indic:6",
                "indic:1?",
            ]
        );
    }

    #[test]
    fn short_meeting_still_detects_at_the_end() {
        let detector: Arc<dyn SpeechEngine> = Arc::new(Detector("en".into()));
        let resolver: Resolver = Arc::new(|_| Ok(("en".into(), Arc::new(Echo("en".into())) as _)));
        let events: Arc<Mutex<Vec<String>>> = Arc::default();
        let ev = events.clone();
        let worker = Worker {
            stop: Arc::new(AtomicBool::new(false)),
            engine: Some(detector),
            routing: Some(Routing {
                resolver,
                detect_candidates: vec!["en".into(), "ar".into(), "hi".into()],
                // More than the meeting has.
                detect_after_s: 10.0,
            }),
            held: vec![],
            held_samples: 0,
            finished: Default::default(),
            busy: Arc::new(AtomicBool::new(false)),
            switch: LanguageSwitch::default(),
            warned_no_engine: false,
            on_event: move |e| {
                if let PipelineEvent::Segment(s) = e {
                    ev.lock().unwrap().push(s.text)
                }
            },
        };
        let (tx, rx) = sync_channel(8);
        let t = std::thread::spawn(move || worker.run(rx));
        tx.send(job(1, 4, true)).unwrap();
        drop(tx);
        t.join().unwrap();
        assert_eq!(*events.lock().unwrap(), ["en:4"]);
    }

    #[test]
    fn a_cancelled_worker_skips_queued_jobs() {
        let events: Arc<Mutex<Vec<String>>> = Arc::default();
        let ev = events.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let worker = Worker {
            stop: stop.clone(),
            engine: Some(Arc::new(Echo("en".into()))),
            routing: None,
            held: vec![],
            held_samples: 0,
            finished: Default::default(),
            busy: Arc::new(AtomicBool::new(false)),
            switch: LanguageSwitch::default(),
            warned_no_engine: false,
            on_event: move |e| {
                if let PipelineEvent::Segment(s) = e {
                    ev.lock().unwrap().push(s.text)
                }
            },
        };
        let (tx, rx) = sync_channel(8);
        tx.send(job(1, 1, true)).unwrap();
        stop.store(true, Ordering::SeqCst);
        tx.send(job(2, 2, true)).unwrap();
        drop(tx);
        // The worker starts after the stop: nothing queued is transcribed.
        std::thread::spawn(move || worker.run(rx)).join().unwrap();
        assert!(events.lock().unwrap().is_empty());
    }

    #[test]
    fn wer_basics() {
        assert_eq!(word_error_rate("a b c", "a b c"), 0.0);
        assert!((word_error_rate("a b c d", "a x c") - 0.5).abs() < 1e-9);
        assert_eq!(word_error_rate("Hello, world.", "hello world"), 0.0);
    }
}
