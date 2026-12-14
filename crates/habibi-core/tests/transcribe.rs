//! English transcription with Parakeet on sherpa-onnx, on two short LibriSpeech clips.
//!
//! These tests need the real models (~660 MB). They download them through the
//! model manager (so the real download path is tested too) into
//! `$HABIBI_TEST_MODELS`, or `target/test-models` by default.
//!
//! They run when `HABIBI_RUN_MODEL_TESTS=1` is set (CI sets it) or when the models
//! are already downloaded; otherwise they print a note and pass.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use habibi_core::audio::StreamKind;
use habibi_core::engine::{ModelSlot, ParakeetEngine, SpeechEngine};
use habibi_core::models::{CancelFlag, ModelManager, catalogue};
use habibi_core::pipeline::{PipelineConfig, PipelineEvent, Segment, Transcriber, word_error_rate};

const CLIP_000: &str = "CONCORD RETURNED TO ITS PLACE AMIDST THE TENTS";
const CLIP_002: &str =
    "CONGRATULATIONS WERE POURED IN UPON THE PRINCESS EVERYWHERE DURING HER JOURNEY";

fn models_root() -> PathBuf {
    std::env::var_os("HABIBI_TEST_MODELS")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-models"))
}

/// Download (or reuse) the models, or return None to skip.
fn models() -> Option<(PathBuf, PathBuf)> {
    let mm = ModelManager::new(models_root());
    let (asr, vad) = (catalogue::parakeet_en(), catalogue::silero_vad());
    let present = mm.is_installed(&asr) && mm.is_installed(&vad);
    if !present && std::env::var("HABIBI_RUN_MODEL_TESTS").as_deref() != Ok("1") {
        eprintln!(
            "skipping: set HABIBI_RUN_MODEL_TESTS=1 to download the models and run this test"
        );
        return None;
    }
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    // One download at a time; tests in this file run in parallel.
    static LOCK: Mutex<()> = Mutex::new(());
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let cancel = CancelFlag::default();
    let asr_dir = rt
        .block_on(mm.ensure(&asr, &cancel, |p| {
            eprint!(
                "\rdownloading Parakeet: {} / {} MB",
                p.bytes_done / 1_000_000,
                p.bytes_total / 1_000_000
            )
        }))
        .expect("download Parakeet");
    let vad_dir = rt
        .block_on(mm.ensure(&vad, &cancel, |_| {}))
        .expect("download Silero VAD");
    Some((asr_dir, vad_dir))
}

fn fixture(name: &str) -> Vec<f32> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    let mut r = hound::WavReader::open(&path).unwrap();
    assert_eq!(r.spec().sample_rate, 16_000);
    assert_eq!(r.spec().channels, 1);
    r.samples::<i16>()
        .map(|s| s.unwrap() as f32 / i16::MAX as f32)
        .collect()
}

/// Both tests share one loaded model, as the app does.
fn engine(asr_dir: &Path) -> Arc<dyn SpeechEngine> {
    static SLOT: std::sync::OnceLock<ModelSlot> = std::sync::OnceLock::new();
    SLOT.get_or_init(ModelSlot::new)
        .get_or_load(catalogue::PARAKEET_EN_ID, || {
            Ok(Arc::new(ParakeetEngine::load(
                catalogue::PARAKEET_EN_ID,
                asr_dir,
                2,
            )?))
        })
        .expect("load Parakeet")
}

#[test]
fn parakeet_transcribes_english_clips() {
    let Some((asr_dir, _)) = models() else { return };
    let engine = engine(&asr_dir);
    for (clip, reference) in [
        ("en-libri_000.wav", CLIP_000),
        ("en-libri_002.wav", CLIP_002),
    ] {
        let text = engine.transcribe(&fixture(clip)).unwrap();
        let wer = word_error_rate(reference, &text);
        eprintln!("{clip}: {text:?} (WER {:.1}%)", wer * 100.0);
        assert!(wer <= 0.10, "{clip}: WER {wer:.2} for {text:?}");
    }
}

#[test]
fn live_pipeline_streams_segments_per_speaker() {
    let Some((asr_dir, vad_dir)) = models() else {
        return;
    };
    let engine = engine(&asr_dir);
    let events: Arc<Mutex<Vec<Segment>>> = Arc::default();
    let errors: Arc<Mutex<Vec<String>>> = Arc::default();
    let (ev, er) = (events.clone(), errors.clone());
    let mut t = Transcriber::start(
        engine,
        &vad_dir,
        PipelineConfig::default(),
        move |e| match e {
            PipelineEvent::Segment(s) => ev.lock().unwrap().push(s),
            PipelineEvent::Error { message } => er.lock().unwrap().push(message),
            PipelineEvent::Language { .. } => {}
        },
    )
    .unwrap();

    // "You" says clip 000, "Others" says clip 002, both fed in 100 ms chunks
    // the way capture delivers them, with a second of silence after each.
    let silence = vec![0.0f32; 16_000];
    let you: Vec<f32> = [fixture("en-libri_000.wav"), silence.clone()].concat();
    let others: Vec<f32> = [silence.clone(), fixture("en-libri_002.wav"), silence].concat();
    let chunk = 1_600;
    let n = you.len().max(others.len()).div_ceil(chunk);
    for i in 0..n {
        let r = |v: &[f32]| v[(i * chunk).min(v.len())..((i + 1) * chunk).min(v.len())].to_vec();
        t.push(StreamKind::You, &r(&you));
        t.push(StreamKind::Others, &r(&others));
    }
    t.finish();

    assert!(
        errors.lock().unwrap().is_empty(),
        "{:?}",
        errors.lock().unwrap()
    );
    let segs = events.lock().unwrap().clone();
    let finals = |k: StreamKind| -> (String, Vec<Segment>) {
        let f: Vec<Segment> = segs
            .iter()
            .filter(|s| s.is_final && s.stream == k)
            .cloned()
            .collect();
        (
            f.iter()
                .map(|s| s.text.as_str())
                .collect::<Vec<_>>()
                .join(" "),
            f,
        )
    };
    let (you_text, you_segs) = finals(StreamKind::You);
    let (others_text, others_segs) = finals(StreamKind::Others);
    eprintln!("You: {you_text:?}\nOthers: {others_text:?}");
    assert!(!you_segs.is_empty() && !others_segs.is_empty());
    assert!(word_error_rate(CLIP_000, &you_text) <= 0.15, "{you_text:?}");
    assert!(
        word_error_rate(CLIP_002, &others_text) <= 0.15,
        "{others_text:?}"
    );
    // The others' speech starts after the one-second lead-in.
    assert!(others_segs[0].start_ms >= 600, "{:?}", others_segs[0]);
    // Interim lines, when there are any, share their final line's id.
    for s in segs.iter().filter(|s| !s.is_final) {
        assert!(
            segs.iter().any(|f| f.is_final && f.id == s.id),
            "orphan interim {s:?}"
        );
    }
}
