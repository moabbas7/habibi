//! Speech engines.
//!
//! Every engine turns 16 kHz mono audio into text. sherpa-onnx (Parakeet) is the
//! only one in this version. whisper.cpp (the Arabic models) and the notes LLM
//! (llama.cpp) are added behind this same trait later.

use std::path::Path;
use std::sync::{Arc, Mutex};

use crate::audio::SAMPLE_RATE;

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error(
        "The speech model in {0} could not be loaded. It may be damaged: delete the folder and download it again."
    )]
    Load(String),
    #[error("The speech model file {0} is missing.")]
    Missing(String),
    #[error("Transcription failed: {0}")]
    Decode(String),
}

pub trait SpeechEngine: Send + Sync {
    /// The catalogue id of the loaded model.
    fn model_id(&self) -> &str;
    /// Transcribe one segment of 16 kHz mono audio.
    fn transcribe(&self, samples: &[f32]) -> Result<String, EngineError>;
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
        let path = |name: &str| -> Result<String, EngineError> {
            let p = dir.join(name);
            if p.exists() {
                Ok(p.to_string_lossy().into_owned())
            } else {
                Err(EngineError::Missing(p.display().to_string()))
            }
        };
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
        let stream = self.recognizer.create_stream();
        stream.accept_waveform(SAMPLE_RATE as i32, samples);
        self.recognizer.decode(&stream);
        let result = stream
            .get_result()
            .ok_or_else(|| EngineError::Decode("no result".into()))?;
        Ok(result.text.trim().to_string())
    }
}

/// Holds at most one loaded speech model.
///
/// Loading a different model first drops the current one, so two speech
/// models are never resident at the same time on an 8 GB machine.
#[derive(Default)]
pub struct ModelSlot {
    inner: Mutex<Option<Arc<dyn SpeechEngine>>>,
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
