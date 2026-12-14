//! Indian pack: IndicConformer (Hindi) on sherpa-onnx, on one FLEURS clip.
//! Light (198 MB): runs under `HABIBI_RUN_MODEL_TESTS=1`, as CI does.

mod common;

use std::sync::{Arc, Mutex};

use common::*;
use habibi_core::audio::StreamKind;
use habibi_core::catalogue;
use habibi_core::engine::{ModelSlot, NemoCtcEngine, SpeechEngine};
use habibi_core::languages;
use habibi_core::pipeline::{PipelineEvent, Transcriber};

#[test]
fn indicconformer_transcribes_hindi() {
    let _serial = serial();
    let spec = catalogue::indicconformer("hi").unwrap();
    let Some(dirs) = light_models(std::slice::from_ref(&spec)) else {
        return;
    };
    let slot = ModelSlot::new();
    let engine = slot
        .get_or_load(&spec.id, || {
            Ok(Arc::new(NemoCtcEngine::load(&spec.id, &dirs[0], 2)?))
        })
        .unwrap();
    let text = engine.transcribe(&fixture(HI_CLIP)).unwrap();
    let (w, c) = (wer(HI_REF, &text), cer(HI_REF, &text));
    eprintln!(
        "hi: {text:?} (WER {:.0}%, CER {:.0}%)",
        w * 100.0,
        c * 100.0
    );
    assert!(
        share_in(&text, DEVANAGARI) > 0.9,
        "not Devanagari: {text:?}"
    );
    // Research: 11.4% WER over 25 FLEURS clips. One clip varies more.
    assert!(w <= 0.35 && c <= 0.15, "{text:?}");
}

#[test]
fn hindi_through_the_live_pipeline() {
    let _serial = serial();
    let (spec, vad) = (
        catalogue::indicconformer("hi").unwrap(),
        catalogue::silero_vad(),
    );
    let Some(dirs) = light_models(&[spec.clone(), vad]) else {
        return;
    };
    let lang = languages::get("hi").unwrap();
    let engine: Arc<dyn SpeechEngine> =
        Arc::new(NemoCtcEngine::load(&spec.id, &dirs[0], 2).unwrap());
    let finals: Arc<Mutex<Vec<String>>> = Arc::default();
    let f = finals.clone();
    let mut t = Transcriber::start(engine, &dirs[1], lang.pipeline_config(), move |e| {
        if let PipelineEvent::Segment(s) = e
            && s.is_final
        {
            f.lock().unwrap().push(s.text);
        }
    })
    .unwrap();
    let audio = [fixture(HI_CLIP), vec![0.0; 16_000]].concat();
    for chunk in audio.chunks(1_600) {
        t.push(StreamKind::Others, chunk);
    }
    t.finish();
    let text = finals.lock().unwrap().join(" ");
    eprintln!("live hi: {text:?}");
    assert!(cer(HI_REF, &text) <= 0.2, "{text:?}");
}
