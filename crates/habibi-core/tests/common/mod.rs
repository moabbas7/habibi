//! Shared helpers for the model tests: downloading through the model manager,
//! reading fixture clips, and scoring text in any script.
//!
//! Two switches control the tests that need real models:
//! - `HABIBI_RUN_MODEL_TESTS=1`: the light ones (Parakeet, one IndicConformer
//!   language, Whisper base). CI sets it.
//! - `HABIBI_RUN_HEAVY_MODEL_TESTS=1`: the Whisper turbo tests (2 × 574 MB
//!   downloads, ~0.85 GB of memory each). Not run on every push.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use habibi_core::models::{CancelFlag, ModelManager, ModelSpec};

pub fn models_root() -> PathBuf {
    std::env::var_os("HABIBI_TEST_MODELS")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-models"))
}

fn flag(name: &str) -> bool {
    std::env::var(name).as_deref() == Ok("1")
}

pub fn heavy_enabled() -> bool {
    flag("HABIBI_RUN_HEAVY_MODEL_TESTS")
}

/// Download (or reuse) light models, or None to skip.
pub fn light_models(specs: &[ModelSpec]) -> Option<Vec<PathBuf>> {
    let mm = ModelManager::new(models_root());
    let present = specs.iter().all(|s| mm.is_installed(s));
    if !present && !flag("HABIBI_RUN_MODEL_TESTS") {
        eprintln!(
            "skipping: set HABIBI_RUN_MODEL_TESTS=1 to download the models and run this test"
        );
        return None;
    }
    Some(download(&mm, specs))
}

/// Download (or reuse) heavy models, or None to skip.
pub fn heavy_models(specs: &[ModelSpec]) -> Option<Vec<PathBuf>> {
    if !heavy_enabled() {
        eprintln!("skipping: set HABIBI_RUN_HEAVY_MODEL_TESTS=1 to run the Whisper turbo tests");
        return None;
    }
    Some(download(&ModelManager::new(models_root()), specs))
}

fn download(mm: &ModelManager, specs: &[ModelSpec]) -> Vec<PathBuf> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let cancel = CancelFlag::default();
    specs
        .iter()
        .map(|s| {
            let mut tenth = u64::MAX;
            rt.block_on(mm.ensure(s, &cancel, |p| {
                // One line per tenth of the download.
                let t = p.bytes_done * 10 / p.bytes_total.max(1);
                if t != tenth {
                    tenth = t;
                    eprintln!(
                        "downloading {}: {} / {} MB",
                        s.id,
                        p.bytes_done / 1_000_000,
                        p.bytes_total / 1_000_000
                    );
                }
            }))
            .unwrap_or_else(|e| panic!("download {}: {e}", s.id))
        })
        .collect()
}

/// Tests in one binary run on parallel threads; models must not. Every test
/// that loads a model holds this for its whole run.
pub fn serial() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn fixture(name: &str) -> Vec<f32> {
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

/// Lower-case, drop punctuation, and for Arabic strip diacritics and tatweel
/// and unify alef, ya and ta marbuta (as the research's textnorm.py does).
pub fn normalize(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        let c = match c {
            'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
            'ى' => 'ي',
            'ة' => 'ه',
            '\u{064B}'..='\u{0652}' | '\u{0640}' | '\u{200C}' | '\u{200D}' => continue,
            '।' | '॥' | '،' | '؟' | '؛' => ' ',
            c if c.is_ascii_punctuation() => ' ',
            c => c,
        };
        out.push(c);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn edit_distance<T: PartialEq>(r: &[T], h: &[T]) -> usize {
    let mut prev: Vec<usize> = (0..=h.len()).collect();
    for i in 1..=r.len() {
        let mut cur = vec![i; h.len() + 1];
        for j in 1..=h.len() {
            let sub = prev[j - 1] + usize::from(r[i - 1] != h[j - 1]);
            cur[j] = sub.min(prev[j] + 1).min(cur[j - 1] + 1);
        }
        prev = cur;
    }
    prev[h.len()]
}

pub fn wer(reference: &str, hypothesis: &str) -> f64 {
    let (r, h) = (normalize(reference), normalize(hypothesis));
    let r: Vec<&str> = r.split(' ').collect();
    let h: Vec<&str> = h.split(' ').filter(|w| !w.is_empty()).collect();
    edit_distance(&r, &h) as f64 / r.len() as f64
}

/// Character error rate, spaces ignored.
pub fn cer(reference: &str, hypothesis: &str) -> f64 {
    let chars = |s: &str| -> Vec<char> { normalize(s).chars().filter(|c| *c != ' ').collect() };
    let (r, h) = (chars(reference), chars(hypothesis));
    edit_distance(&r, &h) as f64 / r.len() as f64
}

/// Share of letters in `text` that fall in a Unicode block.
pub fn share_in(text: &str, block: std::ops::RangeInclusive<char>) -> f64 {
    let letters: Vec<char> = text.chars().filter(|c| c.is_alphabetic()).collect();
    if letters.is_empty() {
        return 0.0;
    }
    letters.iter().filter(|c| block.contains(*c)).count() as f64 / letters.len() as f64
}

pub const DEVANAGARI: std::ops::RangeInclusive<char> = '\u{0900}'..='\u{097F}';
pub const ARABIC: std::ops::RangeInclusive<char> = '\u{0600}'..='\u{06FF}';

pub const HI_CLIP: &str = "hi-fleurs_019.wav";
pub const HI_REF: &str = "मध्यपूर्व की गर्म जलवायु में घर उतना ज़रूरी नहीं था";
pub const AR_CLIP: &str = "ar-fleurs_019.wav";
pub const AR_REF: &str = "يجمع الإنترنت بين عناصر كلٍّ من التواصل الجماهيري والشخصي";
pub const EN_CLIP: &str = "en-libri_000.wav";
