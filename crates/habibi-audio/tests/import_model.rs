//! Importing with the real English model: a WhatsApp-like voice note and an
//! .m4a are transcribed with Parakeet, and a cancelled import leaves nothing
//! behind and only the one model loaded.
//!
//! Needs Parakeet and Silero VAD (~0.66 GB), downloaded through the model
//! manager into `$HABIBI_TEST_MODELS` or `target/test-models`. Runs when
//! `HABIBI_RUN_MODEL_TESTS=1` is set (CI sets it) or the models are already
//! there; otherwise it prints a note and passes.

#![cfg(target_os = "macos")]

mod common;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use habibi_audio::file::{self, Container};
use habibi_core::engine::{ModelSlot, load_language};
use habibi_core::import::{self, Feed, ImportError, ImportRequest};
use habibi_core::languages;
use habibi_core::meeting::{IMPORT_SPEAKER, MeetingStore, append_line_as};
use habibi_core::models::{CancelFlag, ModelManager, catalogue};
use habibi_core::pipeline::{PipelineEvent, Transcriber, word_error_rate};

use common::{fixtures, read_wav, write_ogg_opus};

const CLIP_002: &str =
    "CONGRATULATIONS WERE POURED IN UPON THE PRINCESS EVERYWHERE DURING HER JOURNEY";

fn models_root() -> PathBuf {
    std::env::var_os("HABIBI_TEST_MODELS")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-models"))
}

/// Models are never loaded by two tests at once.
fn serial() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn models() -> Option<ModelManager> {
    let mm = ModelManager::new(models_root());
    let specs = [catalogue::parakeet_en(), catalogue::silero_vad()];
    if !specs.iter().all(|s| mm.is_installed(s))
        && std::env::var("HABIBI_RUN_MODEL_TESTS").as_deref() != Ok("1")
    {
        eprintln!(
            "skipping: set HABIBI_RUN_MODEL_TESTS=1 to download the models and run this test"
        );
        return None;
    }
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    for s in &specs {
        rt.block_on(mm.ensure(s, &CancelFlag::default(), |_| {}))
            .unwrap_or_else(|e| panic!("download {}: {e}", s.id));
    }
    Some(mm)
}

/// Import a file the way the app does: decode, transcribe through the slot.
fn import_file(
    mm: &ModelManager,
    slot: &ModelSlot,
    store: &MeetingStore,
    path: &Path,
    cancel: &AtomicBool,
    on_progress: &dyn Fn(f64),
) -> Result<String, ImportError> {
    let lang = languages::get("en").unwrap();
    let engine = load_language(slot, mm, &lang, 2).unwrap();
    let mut source = file::open(path).map_err(|e| ImportError::Failed(e.to_string()))?;
    let vad = mm.model_dir(&catalogue::silero_vad());
    let mut config = lang.pipeline_config();
    config.interim_every_s = 0.0;
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    let model = engine.model_id().to_string();
    import::run(
        store,
        source.as_mut(),
        ImportRequest {
            original_name: &name,
            language: &lang.id,
            model: &model,
        },
        |dir| {
            let dir = dir.to_path_buf();
            let t = Transcriber::start(engine, &vad, config, move |ev| {
                if let PipelineEvent::Segment(seg) = ev {
                    append_line_as(&dir, &seg, IMPORT_SPEAKER).unwrap();
                }
            })
            .map_err(|e| e.to_string())?;
            Ok(Box::new(t) as Box<dyn Feed>)
        },
        cancel,
        &|p| on_progress(p.done_s),
    )
}

#[test]
fn imports_a_voice_note_and_an_m4a_with_parakeet() {
    let _g = serial();
    let Some(mm) = models() else { return };
    let tmp = tempfile::tempdir().unwrap();
    let clip = fixtures().join("en-libri_002.wav");
    let opus = tmp.path().join("WhatsApp Ptt 2026-12-10 at 14.03.22.opus");
    write_ogg_opus(&read_wav(&clip), &opus, 16_000, 1);
    let m4a = tmp.path().join("Voice Memo.m4a");
    file::encode_aac(&clip, &m4a, Container::M4a).unwrap();

    let store = MeetingStore::new(tmp.path().join("Habibi"));
    let slot = ModelSlot::new();
    for path in [&opus, &m4a] {
        let id = import_file(&mm, &slot, &store, path, &AtomicBool::new(false), &|_| {}).unwrap();
        let m = store.read(&id).unwrap();
        let name = path.file_name().unwrap().to_string_lossy();
        assert_eq!(m.summary.imported_from.as_deref(), Some(name.as_ref()));
        assert_eq!(m.summary.language, "en");
        let text: Vec<&str> = m.lines.iter().map(|l| l.text.as_str()).collect();
        let text = text.join(" ");
        let wer = word_error_rate(CLIP_002, &text);
        eprintln!("{name}: {text:?} (WER {wer:.2})");
        assert!(wer < 0.15, "{name}: WER {wer:.2}: {text}");
        assert!(m.lines.iter().all(|l| l.speaker == "Speaker"));
    }
}

#[test]
fn a_cancelled_import_leaves_nothing_and_one_model() {
    let _g = serial();
    let Some(mm) = models() else { return };
    let tmp = tempfile::tempdir().unwrap();
    // About 50 s: the clip ten times with a second of silence between.
    let clip = read_wav(&fixtures().join("en-libri_002.wav"));
    let mut long = vec![];
    for _ in 0..10 {
        long.extend(&clip);
        long.extend(std::iter::repeat_n(0.0, 16_000));
    }
    let opus = tmp.path().join("long voice note.opus");
    write_ogg_opus(&long, &opus, 16_000, 1);

    let store = MeetingStore::new(tmp.path().join("Habibi"));
    let slot = ModelSlot::new();
    let cancel = Arc::new(AtomicBool::new(false));
    let c = cancel.clone();
    let r = import_file(&mm, &slot, &store, &opus, &cancel, &move |done_s| {
        if done_s > 5.0 {
            c.store(true, Ordering::SeqCst);
        }
    });
    assert_eq!(r, Err(ImportError::Cancelled));
    assert!(store.list().is_empty());
    assert_eq!(
        std::fs::read_dir(store.root()).unwrap().count(),
        0,
        "the import's folder is gone"
    );
    // The transcriber let go of the model: only the slot holds it.
    let key = languages::get("en").unwrap().engine_key();
    assert_eq!(slot.loaded().as_deref(), Some(key.as_str()));
    slot.unload();
    assert!(slot.all_freed(), "no engine outlived the cancelled import");
}
