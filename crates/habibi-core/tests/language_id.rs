//! Automatic language detection (Whisper base on whisper.cpp) and switching
//! between real models with only one loaded at a time.
//! Light (Whisper base 60 MB, IndicConformer Hindi 198 MB, Parakeet 660 MB):
//! runs under `HABIBI_RUN_MODEL_TESTS=1`, as CI does.

mod common;

use std::sync::{Arc, Mutex};

use common::*;
use habibi_core::audio::StreamKind;
use habibi_core::catalogue;
use habibi_core::engine::{ModelSlot, load_detector, load_language};
use habibi_core::languages::{self, DETECT_AFTER_S};
use habibi_core::models::ModelManager;
use habibi_core::pipeline::{PipelineConfig, PipelineEvent, Resolver, Routing, Transcriber};

#[test]
fn whisper_base_tells_english_arabic_and_hindi_apart() {
    let _serial = serial();
    if light_models(&[catalogue::whisper_base_lid()]).is_none() {
        return;
    }
    let mm = ModelManager::new(models_root());
    let slot = ModelSlot::new();
    let lid = load_detector(&slot, &mm, 2).unwrap();
    let detector = lid.detector().unwrap();
    for (clip, want) in [(EN_CLIP, "en"), (HI_CLIP, "hi"), (AR_CLIP, "ar")] {
        let got = detector
            .detect(&fixture(clip), &["en", "ar", "hi"])
            .unwrap();
        eprintln!("{clip}: {got}");
        assert_eq!(got, want, "{clip}");
    }
}

/// English -> Hindi -> English on the real models: each load happens only
/// after the previous model is gone.
#[test]
fn switching_languages_frees_the_old_model_first() {
    let _serial = serial();
    let specs = [
        catalogue::parakeet_en(),
        catalogue::indicconformer("hi").unwrap(),
    ];
    if light_models(&specs).is_none() {
        return;
    }
    let mm = ModelManager::new(models_root());
    let slot = ModelSlot::new();
    let mut engine = load_language(&slot, &mm, &languages::get("en").unwrap(), 2).unwrap();
    for (id, clip) in [("hi", HI_CLIP), ("en", EN_CLIP)] {
        let old = Arc::downgrade(&engine);
        drop(engine); // what the pipeline worker does before it switches
        let lang = languages::get(id).unwrap();
        engine = load_language(&slot, &mm, &lang, 2).unwrap();
        assert!(
            old.upgrade().is_none(),
            "two models resident after switching to {id}"
        );
        assert_eq!(slot.loaded().as_deref(), Some(lang.engine_key().as_str()));
        let text = engine.transcribe(&fixture(clip)).unwrap();
        eprintln!("{id}: {text:?}");
        assert!(!text.is_empty());
    }
    drop(engine);
    slot.unload();
    assert_eq!(slot.loaded(), None);
}

/// A meeting started on "Detect automatically": the detector hears Hindi,
/// is freed, and IndicConformer transcribes the speech held during detection.
#[test]
fn detection_hands_off_to_the_detected_language() {
    let _serial = serial();
    let specs = [
        catalogue::whisper_base_lid(),
        catalogue::indicconformer("hi").unwrap(),
        catalogue::silero_vad(),
    ];
    let Some(dirs) = light_models(&specs) else {
        return;
    };
    let mm = Arc::new(ModelManager::new(models_root()));
    let slot = Arc::new(ModelSlot::new());
    let detector = load_detector(&slot, &mm, 2).unwrap();
    let weak_detector = Arc::downgrade(&detector);
    let (mm2, slot2) = (mm.clone(), slot.clone());
    let resolver: Resolver = Arc::new(move |target| {
        // Only the Hindi model counts as installed, so "hi" must map to it.
        let installed = |id: &str| id == catalogue::indicconformer_id("hi");
        let lang = languages::resolve_target(&target, installed, None)
            .expect("an installed language for the target");
        let engine = load_language(&slot2, &mm2, &lang, 2)?;
        Ok((lang.id, engine))
    });
    let events: Arc<Mutex<Vec<PipelineEvent>>> = Arc::default();
    let ev = events.clone();
    let mut t = Transcriber::start_with(
        detector,
        Some(Routing {
            resolver,
            detect_candidates: vec!["en".into(), "ar".into(), "hi".into()],
            detect_after_s: DETECT_AFTER_S,
        }),
        &dirs[2],
        PipelineConfig::for_detection(),
        move |e| ev.lock().unwrap().push(e),
    )
    .unwrap();
    let audio = [fixture(HI_CLIP), vec![0.0; 16_000]].concat();
    for chunk in audio.chunks(1_600) {
        t.push(StreamKind::Others, chunk);
    }
    t.finish();
    assert!(weak_detector.upgrade().is_none(), "detector still resident");
    let events = events.lock().unwrap();
    let langs: Vec<(String, bool)> = events
        .iter()
        .filter_map(|e| match e {
            PipelineEvent::Language { id, detected } => Some((id.clone(), *detected)),
            _ => None,
        })
        .collect();
    assert_eq!(langs, [("hi".to_string(), true)], "{events:?}");
    let text: Vec<&str> = events
        .iter()
        .filter_map(|e| match e {
            PipelineEvent::Segment(s) if s.is_final => Some(s.text.as_str()),
            _ => None,
        })
        .collect();
    let text = text.join(" ");
    eprintln!("detected hi: {text:?}");
    assert!(cer(HI_REF, &text) <= 0.2, "{text:?}");
    assert_eq!(
        slot.loaded().as_deref(),
        Some(catalogue::indicconformer_id("hi").as_str())
    );
}
