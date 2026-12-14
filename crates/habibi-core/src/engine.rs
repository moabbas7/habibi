//! Speech engines.
//!
//! Every engine turns 16 kHz mono audio into text:
//! - sherpa-onnx runs Parakeet (English) and IndicConformer (Indian languages);
//! - whisper.cpp runs the Whisper models (Arabic, Hinglish) and Whisper base,
//!   which only detects the language.
//!
//! Every loaded model, the detector included, goes through [`ModelSlot`], so only
//! one is ever resident.

use std::path::Path;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use crate::audio::SAMPLE_RATE;

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error(
        "The speech model in {0} could not be loaded. It may be damaged: delete the folder and download it again."
    )]
    Load(String),
    #[error("The speech model file {0} is missing.")]
    Missing(String),
    #[error("{0} isn't downloaded yet. Download it in Settings → Language packs.")]
    NotDownloaded(String),
    #[error("Transcription failed: {0}")]
    Decode(String),
}

pub trait SpeechEngine: Send + Sync {
    /// The key the engine is loaded under: the catalogue id, plus the language
    /// for Whisper models (see `Language::engine_key`).
    fn model_id(&self) -> &str;
    /// Transcribe one segment of 16 kHz mono audio.
    fn transcribe(&self, samples: &[f32]) -> Result<String, EngineError>;
    /// Whether re-decoding speech in progress is cheap enough for interim lines.
    fn interim(&self) -> bool {
        true
    }
    /// Set when this "engine" is the language detector rather than a transcriber.
    fn detector(&self) -> Option<&dyn LanguageDetector> {
        None
    }
}

/// Picks the spoken language from a few seconds of speech.
pub trait LanguageDetector: Send + Sync {
    /// The most likely of `candidates` (ISO 639-1 codes such as "ar").
    fn detect(&self, samples: &[f32], candidates: &[&str]) -> Result<String, EngineError>;
}

fn existing(dir: &Path, name: &str) -> Result<String, EngineError> {
    let p = dir.join(name);
    if p.exists() {
        Ok(p.to_string_lossy().into_owned())
    } else {
        Err(EngineError::Missing(p.display().to_string()))
    }
}

/// NVIDIA Parakeet TDT (a NeMo transducer) on sherpa-onnx.
pub struct ParakeetEngine {
    id: String,
    recognizer: sherpa_onnx::OfflineRecognizer,
}

impl ParakeetEngine {
    /// Load from a folder holding encoder/decoder/joiner `.int8.onnx` and `tokens.txt`.
    /// `threads` is kept low so recording and the UI stay responsive.
    pub fn load(id: &str, dir: &Path, threads: i32) -> Result<Self, EngineError> {
        let path = |name: &str| existing(dir, name);
        let mut config = sherpa_onnx::OfflineRecognizerConfig::default();
        config.model_config.transducer = sherpa_onnx::OfflineTransducerModelConfig {
            encoder: Some(path("encoder.int8.onnx")?),
            decoder: Some(path("decoder.int8.onnx")?),
            joiner: Some(path("joiner.int8.onnx")?),
        };
        config.model_config.tokens = Some(path("tokens.txt")?);
        config.model_config.model_type = Some("nemo_transducer".into());
        config.model_config.num_threads = threads;
        config.model_config.provider = Some("cpu".into());
        let recognizer = sherpa_onnx::OfflineRecognizer::create(&config)
            .ok_or_else(|| EngineError::Load(dir.display().to_string()))?;
        Ok(Self {
            id: id.to_string(),
            recognizer,
        })
    }
}

impl SpeechEngine for ParakeetEngine {
    fn model_id(&self) -> &str {
        &self.id
    }

    fn transcribe(&self, samples: &[f32]) -> Result<String, EngineError> {
        sherpa_text(&self.recognizer, samples)
    }
}

fn sherpa_text(
    recognizer: &sherpa_onnx::OfflineRecognizer,
    samples: &[f32],
) -> Result<String, EngineError> {
    let stream = recognizer.create_stream();
    stream.accept_waveform(SAMPLE_RATE as i32, samples);
    recognizer.decode(&stream);
    let result = stream
        .get_result()
        .ok_or_else(|| EngineError::Decode("no result".into()))?;
    Ok(result.text.trim().to_string())
}

/// AI4Bharat IndicConformer (a NeMo CTC model) on sherpa-onnx: one model per language.
pub struct NemoCtcEngine {
    id: String,
    recognizer: sherpa_onnx::OfflineRecognizer,
}

impl NemoCtcEngine {
    /// Load from a folder holding `model.int8.onnx` and `tokens.txt`.
    pub fn load(id: &str, dir: &Path, threads: i32) -> Result<Self, EngineError> {
        let mut config = sherpa_onnx::OfflineRecognizerConfig::default();
        config.model_config.nemo_ctc = sherpa_onnx::OfflineNemoEncDecCtcModelConfig {
            model: Some(existing(dir, "model.int8.onnx")?),
        };
        config.model_config.tokens = Some(existing(dir, "tokens.txt")?);
        config.model_config.model_type = Some("nemo_ctc".into());
        config.model_config.num_threads = threads;
        config.model_config.provider = Some("cpu".into());
        let recognizer = sherpa_onnx::OfflineRecognizer::create(&config)
            .ok_or_else(|| EngineError::Load(dir.display().to_string()))?;
        Ok(Self {
            id: id.to_string(),
            recognizer,
        })
    }
}

impl SpeechEngine for NemoCtcEngine {
    fn model_id(&self) -> &str {
        &self.id
    }

    fn transcribe(&self, samples: &[f32]) -> Result<String, EngineError> {
        sherpa_text(&self.recognizer, samples)
    }
}

/// Whether whisper.cpp may use the GPU (Metal). `HABIBI_WHISPER_CPU=1` turns it
/// off, for machines without a usable GPU such as CI runners.
pub fn whisper_use_gpu() -> bool {
    std::env::var("HABIBI_WHISPER_CPU").as_deref() != Ok("1")
}

fn whisper_context(path: &Path) -> Result<whisper_rs::WhisperContext, EngineError> {
    if !path.exists() {
        return Err(EngineError::Missing(path.display().to_string()));
    }
    // Send whisper.cpp's chatter to the log instead of stderr.
    whisper_rs::install_logging_hooks();
    let params = whisper_rs::WhisperContextParameters {
        use_gpu: whisper_use_gpu(),
        ..Default::default()
    };
    whisper_rs::WhisperContext::new_with_params(path, params)
        .map_err(|_| EngineError::Load(path.display().to_string()))
}

/// Whisper needs at least a second of audio; pad shorter segments with silence.
fn padded(samples: &[f32]) -> std::borrow::Cow<'_, [f32]> {
    let min = SAMPLE_RATE as usize + SAMPLE_RATE as usize / 10;
    if samples.len() >= min {
        std::borrow::Cow::Borrowed(samples)
    } else {
        let mut v = samples.to_vec();
        v.resize(min, 0.0);
        std::borrow::Cow::Owned(v)
    }
}

/// A Whisper model on whisper.cpp, decoding in one fixed language.
pub struct WhisperEngine {
    key: String,
    lang: String,
    threads: i32,
    // The state holds the decoder's buffers: made once and reused.
    state: Mutex<whisper_rs::WhisperState>,
    _ctx: whisper_rs::WhisperContext,
}

impl WhisperEngine {
    /// `key` is the slot key, `file` the ggml model and `lang` an ISO 639-1 code.
    pub fn load(key: &str, file: &Path, lang: &str, threads: i32) -> Result<Self, EngineError> {
        let ctx = whisper_context(file)?;
        let state = ctx
            .create_state()
            .map_err(|_| EngineError::Load(file.display().to_string()))?;
        Ok(Self {
            key: key.to_string(),
            lang: lang.to_string(),
            threads,
            state: Mutex::new(state),
            _ctx: ctx,
        })
    }
}

impl SpeechEngine for WhisperEngine {
    fn model_id(&self) -> &str {
        &self.key
    }

    fn transcribe(&self, samples: &[f32]) -> Result<String, EngineError> {
        use whisper_rs::{FullParams, SamplingStrategy};
        let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        p.set_language(Some(&self.lang));
        p.set_n_threads(self.threads);
        p.set_translate(false);
        // Each segment is decoded on its own: no carried-over text to loop on.
        p.set_no_context(true);
        p.set_no_timestamps(true);
        p.set_print_special(false);
        p.set_print_progress(false);
        p.set_print_realtime(false);
        p.set_print_timestamps(false);
        p.set_suppress_blank(true);
        p.set_suppress_nst(true);
        let audio = padded(samples);
        let mut state = self.state.lock().unwrap();
        state
            .full(p, &audio)
            .map_err(|e| EngineError::Decode(e.to_string()))?;
        let text: Vec<String> = state
            .as_iter()
            .filter_map(|seg| seg.to_str_lossy().ok().map(|t| t.trim().to_string()))
            .filter(|t| !t.is_empty())
            .collect();
        Ok(text.join(" "))
    }

    /// Whisper always processes a 30 s window, so re-decoding speech in
    /// progress every couple of seconds would keep the worker busy.
    fn interim(&self) -> bool {
        false
    }
}

/// Whisper base used only to identify the language (English, Arabic or Hindi).
pub struct WhisperLid {
    key: String,
    threads: usize,
    state: Mutex<whisper_rs::WhisperState>,
    _ctx: whisper_rs::WhisperContext,
}

impl WhisperLid {
    pub fn load(key: &str, file: &Path, threads: usize) -> Result<Self, EngineError> {
        let ctx = whisper_context(file)?;
        let state = ctx
            .create_state()
            .map_err(|_| EngineError::Load(file.display().to_string()))?;
        Ok(Self {
            key: key.to_string(),
            threads: threads.max(1),
            state: Mutex::new(state),
            _ctx: ctx,
        })
    }
}

impl LanguageDetector for WhisperLid {
    fn detect(&self, samples: &[f32], candidates: &[&str]) -> Result<String, EngineError> {
        // Whisper looks at the first 30 s at most.
        let audio = padded(&samples[..samples.len().min(SAMPLE_RATE as usize * 30)]);
        let mut state = self.state.lock().unwrap();
        state
            .pcm_to_mel(&audio, self.threads)
            .map_err(|e| EngineError::Decode(e.to_string()))?;
        let (_, probs) = state
            .lang_detect(0, self.threads)
            .map_err(|e| EngineError::Decode(e.to_string()))?;
        candidates
            .iter()
            .filter_map(|c| {
                let id = whisper_rs::get_lang_id(c)? as usize;
                Some((*c, probs.get(id).copied().unwrap_or(0.0)))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(c, _)| c.to_string())
            .ok_or_else(|| EngineError::Decode("no candidate languages".into()))
    }
}

impl SpeechEngine for WhisperLid {
    fn model_id(&self) -> &str {
        &self.key
    }

    fn transcribe(&self, _: &[f32]) -> Result<String, EngineError> {
        Err(EngineError::Decode(
            "the language detector does not transcribe".into(),
        ))
    }

    fn detector(&self) -> Option<&dyn LanguageDetector> {
        Some(self)
    }
}

/// Load a meeting language's model through the slot (freeing whatever else is loaded).
pub fn load_language(
    slot: &ModelSlot,
    models: &crate::models::ModelManager,
    lang: &crate::languages::Language,
    threads: i32,
) -> Result<Arc<dyn SpeechEngine>, EngineError> {
    use crate::languages::EngineKind;
    let spec = crate::catalogue::get(&lang.model_id)
        .ok_or_else(|| EngineError::Missing(lang.model_id.clone()))?;
    if !models.is_installed(&spec) {
        return Err(EngineError::NotDownloaded(lang.name.clone()));
    }
    let dir = models.model_dir(&spec);
    let key = lang.engine_key();
    slot.get_or_load(&key, || -> Result<Arc<dyn SpeechEngine>, EngineError> {
        Ok(match &lang.engine {
            EngineKind::Parakeet => Arc::new(ParakeetEngine::load(&key, &dir, threads)?),
            EngineKind::NemoCtc => Arc::new(NemoCtcEngine::load(&key, &dir, threads)?),
            EngineKind::Whisper { lang } => Arc::new(WhisperEngine::load(
                &key,
                &dir.join(&spec.files[0].name),
                lang,
                threads,
            )?),
        })
    })
}

/// Load the language detector (Whisper base) through the slot.
pub fn load_detector(
    slot: &ModelSlot,
    models: &crate::models::ModelManager,
    threads: usize,
) -> Result<Arc<dyn SpeechEngine>, EngineError> {
    let spec = crate::catalogue::whisper_base_lid();
    if !models.is_installed(&spec) {
        return Err(EngineError::NotDownloaded(
            "Automatic language detection".into(),
        ));
    }
    let file = models.model_dir(&spec).join(&spec.files[0].name);
    slot.get_or_load(
        &spec.id,
        || -> Result<Arc<dyn SpeechEngine>, EngineError> {
            Ok(Arc::new(WhisperLid::load(&spec.id, &file, threads)?))
        },
    )
}

/// Holds at most one loaded speech model.
///
/// Loading a different model first drops the current one, so two speech
/// models are never resident at the same time on an 8 GB machine.
#[derive(Default)]
pub struct ModelSlot {
    inner: Mutex<Option<Arc<dyn SpeechEngine>>>,
    /// Every engine this slot loaded, to tell when their memory is really freed.
    loaded_before: Mutex<Vec<Weak<dyn SpeechEngine>>>,
}

impl ModelSlot {
    pub fn new() -> Self {
        Self::default()
    }

    /// Return the loaded engine if it is `id`; otherwise unload whatever is loaded
    /// and load `id` with `load`.
    pub fn get_or_load(
        &self,
        id: &str,
        load: impl FnOnce() -> Result<Arc<dyn SpeechEngine>, EngineError>,
    ) -> Result<Arc<dyn SpeechEngine>, EngineError> {
        let mut slot = self.inner.lock().unwrap();
        if let Some(engine) = slot.as_ref()
            && engine.model_id() == id
        {
            return Ok(engine.clone());
        }
        // Free the old model before allocating the new one.
        *slot = None;
        let engine = load()?;
        *slot = Some(engine.clone());
        let mut before = self.loaded_before.lock().unwrap();
        before.retain(|w| w.strong_count() > 0);
        before.push(Arc::downgrade(&engine));
        Ok(engine)
    }

    /// The id of the loaded model, if any.
    pub fn loaded(&self) -> Option<String> {
        self.inner
            .lock()
            .unwrap()
            .as_ref()
            .map(|e| e.model_id().to_string())
    }

    /// Drop the slot's reference. Memory is freed once running sessions finish with it.
    pub fn unload(&self) {
        *self.inner.lock().unwrap() = None;
    }

    /// Whether no engine this slot loaded is still in memory (a recording
    /// that ended a moment ago may still hold one).
    pub fn all_freed(&self) -> bool {
        self.loaded_before
            .lock()
            .unwrap()
            .iter()
            .all(|w| w.strong_count() == 0)
    }

    /// Unload, then wait up to `wait` until every engine is really freed.
    /// Returns false if one is still held (by a running session). Used before
    /// the notes model loads, so two models are never resident together.
    pub fn unload_confirmed(&self, wait: Duration) -> bool {
        self.unload();
        let until = Instant::now() + wait;
        loop {
            if self.all_freed() {
                return true;
            }
            if Instant::now() >= until {
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static LIVE: AtomicUsize = AtomicUsize::new(0);

    struct Fake(String);
    impl Fake {
        fn boxed(id: &str) -> Arc<dyn SpeechEngine> {
            LIVE.fetch_add(1, Ordering::SeqCst);
            Arc::new(Fake(id.into()))
        }
    }
    impl Drop for Fake {
        fn drop(&mut self) {
            LIVE.fetch_sub(1, Ordering::SeqCst);
        }
    }
    impl SpeechEngine for Fake {
        fn model_id(&self) -> &str {
            &self.0
        }
        fn transcribe(&self, _: &[f32]) -> Result<String, EngineError> {
            Ok(String::new())
        }
    }

    /// Detector -> language model -> another language model, as a meeting with
    /// automatic detection and then a manual change goes. At no point are two
    /// live, and each load sees zero models resident.
    #[test]
    fn switching_languages_keeps_one_model() {
        // Not counted in LIVE, which the other test checks exactly.
        struct Quiet(String);
        impl SpeechEngine for Quiet {
            fn model_id(&self) -> &str {
                &self.0
            }
            fn transcribe(&self, _: &[f32]) -> Result<String, EngineError> {
                Ok(String::new())
            }
        }
        let quiet = |id: &str| -> Arc<dyn SpeechEngine> { Arc::new(Quiet(id.into())) };
        let slot = ModelSlot::new();
        let mut held = slot
            .get_or_load("whisper-base", || Ok(quiet("whisper-base")))
            .unwrap();
        for next in ["indicconformer-hi", "whisper-turbo@ar", "parakeet"] {
            // The worker drops its own reference first...
            let weak = Arc::downgrade(&held);
            drop(held);
            held = slot
                .get_or_load(next, || {
                    // ...so the slot has freed the old model before this load.
                    assert!(weak.upgrade().is_none(), "old model still resident");
                    Ok(quiet(next))
                })
                .unwrap();
            assert_eq!(slot.loaded().as_deref(), Some(next));
        }
        let weak = Arc::downgrade(&held);
        drop(held);
        slot.unload();
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn only_one_model_is_ever_loaded() {
        let slot = ModelSlot::new();
        slot.get_or_load("a", || Ok(Fake::boxed("a"))).unwrap();
        assert_eq!(LIVE.load(Ordering::SeqCst), 1);
        // Same id: reused, not reloaded.
        slot.get_or_load("a", || panic!("must not reload")).unwrap();
        // Different id: the first is dropped before the second loads.
        slot.get_or_load("b", || {
            assert_eq!(LIVE.load(Ordering::SeqCst), 0, "old model still loaded");
            Ok(Fake::boxed("b"))
        })
        .unwrap();
        assert_eq!(slot.loaded().as_deref(), Some("b"));
        slot.unload();
        assert_eq!(LIVE.load(Ordering::SeqCst), 0);
    }
}
