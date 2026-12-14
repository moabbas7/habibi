//! Arabic pack and Hinglish: Whisper turbo models on whisper.cpp.
//!
//! **Heavy:** two 574 MB downloads and ~0.85 GB of memory per model, so these
//! run only with `HABIBI_RUN_HEAVY_MODEL_TESTS=1` (CI runs them only when the
//! workflow is started by hand). Set `HABIBI_WHISPER_CPU=1` where there is no GPU.

mod common;

use std::sync::Arc;

use common::*;
use habibi_core::catalogue;
use habibi_core::engine::{ModelSlot, load_language};
use habibi_core::languages;
use habibi_core::models::ModelManager;

fn transcribe(slot: &ModelSlot, language: &str, clip: &str) -> String {
    let mm = ModelManager::new(models_root());
    let engine = load_language(slot, &mm, &languages::get(language).unwrap(), 2).unwrap();
    let text = engine.transcribe(&fixture(clip)).unwrap();
    eprintln!("{language}: {text:?}");
    text
}

#[test]
fn arabic_dialect_and_msa_models_transcribe_arabic() {
    let _serial = serial();
    let specs = [
        catalogue::whisper_turbo_ar_dialectal(),
        catalogue::whisper_turbo(),
    ];
    if heavy_models(&specs).is_none() {
        return;
    }
    let slot = ModelSlot::new();
    // Research, FLEURS MSA: dialect model 15.4% WER, stock turbo 11.3%.
    for language in ["ar-eg", "ar-msa"] {
        let text = transcribe(&slot, language, AR_CLIP);
        assert!(share_in(&text, ARABIC) > 0.9, "not Arabic script: {text:?}");
        let w = wer(AR_REF, &text);
        assert!(w <= 0.4, "{language}: WER {w:.2} for {text:?}");
    }
}

#[test]
fn hinglish_uses_whisper_turbo_in_devanagari() {
    let _serial = serial();
    if heavy_models(&[catalogue::whisper_turbo()]).is_none() {
        return;
    }
    let slot = ModelSlot::new();
    let text = transcribe(&slot, "hi-en", HI_CLIP);
    // Native script only: Hindi comes out in Devanagari, not romanized.
    assert!(share_in(&text, DEVANAGARI) > 0.8, "{text:?}");
    // Research: Whisper turbo is far weaker than IndicConformer on Hindi (31.8% WER).
    assert!(cer(HI_REF, &text) <= 0.35, "{text:?}");
}

/// English -> formal Arabic -> Hinglish: the last two share one file but are
/// separate engines (different decoding language), still one at a time.
#[test]
fn switching_to_and_between_whisper_languages_keeps_one_model() {
    let _serial = serial();
    let specs = [catalogue::whisper_turbo(), catalogue::parakeet_en()];
    if heavy_models(&specs).is_none() {
        return;
    }
    let mm = ModelManager::new(models_root());
    let slot = ModelSlot::new();
    let mut engine = load_language(&slot, &mm, &languages::get("en").unwrap(), 2).unwrap();
    for id in ["ar-msa", "hi-en"] {
        let old = Arc::downgrade(&engine);
        drop(engine);
        engine = load_language(&slot, &mm, &languages::get(id).unwrap(), 2).unwrap();
        assert!(
            old.upgrade().is_none(),
            "two models resident after switching to {id}"
        );
    }
    assert_eq!(
        slot.loaded().as_deref(),
        Some("whisper-large-v3-turbo-q5_0@hi")
    );
}
