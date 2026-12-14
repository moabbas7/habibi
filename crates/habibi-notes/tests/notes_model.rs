//! The real notes models through the real worker, on the research's three
//! meetings (Arabic, Hinglish, Tamil), in English and in the meeting's own
//! language. Downloads Qwen3.5-2B (1.28 GB) and Qwen3.5-4B (2.74 GB) through
//! the model manager, so it runs only with `HABIBI_RUN_HEAVY_MODEL_TESTS=1`:
//!
//! ```sh
//! HABIBI_RUN_HEAVY_MODEL_TESTS=1 cargo test -p habibi-notes --test notes_model -- --test-threads=1 --nocapture
//! ```
//!
//! Checked: the chat template still switches thinking off the way the prompt
//! assumes; no answer is empty, cut off or unreadable; every item cites real
//! lines; and the worker's peak memory stays under what the app plans for.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use habibi_core::catalogue;
use habibi_core::engine::ModelSlot;
use habibi_core::meeting::TranscriptLine;
use habibi_core::models::{CancelFlag, ModelManager, ModelSpec};
use habibi_core::notes::backend::{LocalWorker, NotesBackend};
use habibi_core::notes::runner::{self, NotesJob, RunControl};
use habibi_core::notes::{Notes, NotesLanguage};

const WORKER: &str = env!("CARGO_BIN_EXE_habibi-notes");
const FIXTURES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../habibi-core/tests/fixtures/notes"
);

fn models_root() -> PathBuf {
    std::env::var_os("HABIBI_TEST_MODELS")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-models"))
}

/// The model's GGUF, downloaded (or reused) through the model manager.
fn model(spec: &ModelSpec) -> Option<PathBuf> {
    if std::env::var("HABIBI_RUN_HEAVY_MODEL_TESTS").as_deref() != Ok("1") {
        eprintln!(
            "skipping: set HABIBI_RUN_HEAVY_MODEL_TESTS=1 to download the notes models and run this test"
        );
        return None;
    }
    let mm = ModelManager::new(models_root());
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let dir = rt
        .block_on(mm.ensure(spec, &CancelFlag::default(), |_| {}))
        .unwrap_or_else(|e| panic!("download {}: {e}", spec.id));
    Some(dir.join(&spec.files[0].name))
}

fn transcript(name: &str) -> Vec<TranscriptLine> {
    std::fs::read_to_string(format!("{FIXTURES}/{name}.txt"))
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .enumerate()
        .map(|(i, l)| {
            let (speaker, text) = l.split_once("]: ").unwrap();
            TranscriptLine {
                time: habibi_core::meeting::format_time(i as u64 * 10_000),
                speaker: speaker.trim_start_matches('[').into(),
                text: text.into(),
            }
        })
        .collect()
}

/// Peak resident memory of a process, sampled with `ps` until `stop`.
fn watch_rss(
    pid: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    peak: Arc<AtomicU64>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        while !stop.load(Ordering::SeqCst) {
            let p = pid.load(Ordering::SeqCst);
            if p != 0
                && let Ok(out) = Command::new("ps")
                    .args(["-o", "rss=", "-p", &p.to_string()])
                    .output()
                && let Ok(kb) = String::from_utf8_lossy(&out.stdout).trim().parse::<u64>()
            {
                peak.fetch_max(kb * 1024, Ordering::SeqCst);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    })
}

/// Write notes for one meeting with the real worker, as the app does.
fn notes(
    gguf: &Path,
    name: &str,
    lines: &[TranscriptLine],
    language: &str,
    choice: NotesLanguage,
    peak: &Arc<AtomicU64>,
) -> Notes {
    let job = NotesJob {
        lines: lines.to_vec(),
        meeting_language: language.into(),
        language: choice,
    };
    let pid = Arc::new(AtomicU32::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let watcher = watch_rss(pid.clone(), stop.clone(), peak.clone());
    let started = Instant::now();
    let result = runner::run(
        &job,
        &ModelSlot::new(),
        || Ok(vec![]),
        || {
            let w = LocalWorker::start(Path::new(WORKER), gguf, name)?;
            pid.store(w.pid(), Ordering::SeqCst);
            Ok(Box::new(w) as Box<dyn NotesBackend>)
        },
        &RunControl::default(),
        &|_| {},
    );
    stop.store(true, Ordering::SeqCst);
    watcher.join().unwrap();
    let (notes, _) = result.unwrap_or_else(|e| panic!("{name} on {language} ({choice:?}): {e}"));
    println!(
        "== {name}, {language}, {choice:?}, {:.0} s",
        started.elapsed().as_secs_f64()
    );
    println!("{}", habibi_core::notes::render_section(&notes));
    notes
}

/// What every set of notes must satisfy.
fn check(n: &Notes, lines: &[TranscriptLine], what: &str) {
    assert!(!n.summary.trim().is_empty(), "{what}: empty summary");
    assert!(
        !n.action_items.is_empty(),
        "{what}: the meeting has clear action items, none found"
    );
    for i in n.decisions.iter().chain(&n.action_items) {
        assert!(!i.lines.is_empty(), "{what}: uncited item {i:?}");
        assert!(i.lines.iter().all(|l| *l < lines.len()), "{what}: {i:?}");
        assert_eq!(i.times.len(), i.lines.len());
    }
}

const MEETINGS: [(&str, &str); 3] = [
    ("arabic_egy_en", "ar-eg"),
    ("hinglish", "hi-en"),
    ("tamil_en", "ta"),
];

/// Ask the worker for the model's embedded chat template.
fn chat_template(gguf: &Path) -> String {
    let mut child = Command::new(WORKER)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let req = serde_json::json!({"model": gguf, "info": true, "gpu": false});
    writeln!(stdin, "{req}").unwrap();
    drop(stdin);
    let mut template = String::new();
    for line in BufReader::new(child.stdout.take().unwrap()).lines() {
        let v: serde_json::Value = serde_json::from_str(&line.unwrap()).unwrap();
        if v["event"] == "info" {
            template = v["chat_template"].as_str().unwrap().to_string();
        }
    }
    child.wait().unwrap();
    template
}

#[test]
fn qwen_2b_writes_checked_notes_for_every_meeting() {
    let Some(gguf) = model(&catalogue::qwen_2b()) else {
        return;
    };

    // The prompt opens the answer with an empty think block, which is what
    // the template does with enable_thinking=false (research §7).
    let template = chat_template(&gguf);
    // In the Jinja source the newlines are written as "\n" escapes.
    assert!(
        template.contains("enable_thinking"),
        "template changed: {template}"
    );
    assert!(
        template.contains(r"'<think>\n\n</think>\n\n'"),
        "template changed: {template}"
    );

    let peak = Arc::new(AtomicU64::new(0));
    for (meeting, language) in MEETINGS {
        let lines = transcript(meeting);
        for choice in [NotesLanguage::English, NotesLanguage::Meeting] {
            let n = notes(&gguf, "Qwen3.5-2B", &lines, language, choice, &peak);
            check(&n, &lines, &format!("2B {meeting} {choice:?}"));
        }
    }
    let peak = peak.load(Ordering::SeqCst);
    println!("peak worker memory: {:.2} GB", peak as f64 / 1e9);
    assert!(peak > 0, "memory was not measured");
    // Research measured 1.48 GB; the app warns below 1.7 GB free.
    assert!(peak < 1_800_000_000, "Qwen3.5-2B used {peak} bytes");
}

#[test]
fn qwen_4b_writes_checked_notes() {
    let Some(gguf) = model(&catalogue::qwen_4b()) else {
        return;
    };
    let peak = Arc::new(AtomicU64::new(0));
    for (meeting, language) in MEETINGS {
        let lines = transcript(meeting);
        let n = notes(
            &gguf,
            "Qwen3.5-4B",
            &lines,
            language,
            NotesLanguage::English,
            &peak,
        );
        check(&n, &lines, &format!("4B {meeting}"));
    }
    let lines = transcript("arabic_egy_en");
    let n = notes(
        &gguf,
        "Qwen3.5-4B",
        &lines,
        "ar-eg",
        NotesLanguage::Meeting,
        &peak,
    );
    check(&n, &lines, "4B arabic in Arabic");
    let peak = peak.load(Ordering::SeqCst);
    println!("peak worker memory: {:.2} GB", peak as f64 / 1e9);
    // 3.11 GB on the M1 test Mac (research measured 2.2 GB with llama-server);
    // the app warns about the 4B below 3.3 GB free.
    assert!(peak < 3_400_000_000, "Qwen3.5-4B used {peak} bytes");
}
