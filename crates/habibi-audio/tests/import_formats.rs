//! Importing every supported format, and refusing damaged and unsupported
//! files with a clear message. No models: always runs (on macOS).
//!
//! Test files are made from the LibriSpeech fixture `en-libri_000.wav`
//! (CC BY 4.0) while the test runs: WhatsApp-like Ogg Opus with libopus,
//! AAC in .m4a and .mp4 with macOS's encoder. macOS can't write MP3, or video
//! files without much more code, so three tiny files made from the same clip
//! are committed instead (see `crates/habibi-core/tests/fixtures/README.md`).

#![cfg(target_os = "macos")]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use habibi_audio::file::{self, Container, RealCodec};
use habibi_core::audio::SAMPLE_RATE;
use habibi_core::import::DecodeError;
use habibi_core::storage::{self, AudioStorage};

use common::{fixtures, read_wav, source_wav, write_ogg_opus};

/// Loudness every 50 ms.
fn envelope(s: &[f32]) -> Vec<f64> {
    s.chunks(SAMPLE_RATE as usize / 20)
        .map(|c| (c.iter().map(|&x| (x * x) as f64).sum::<f64>() / c.len() as f64).sqrt())
        .collect()
}

/// The best correlation of two envelopes within ±200 ms (codecs add delay).
fn similarity(a: &[f32], b: &[f32]) -> f64 {
    let (ea, eb) = (envelope(a), envelope(b));
    let corr = |x: &[f64], y: &[f64]| {
        let n = x.len().min(y.len());
        let (x, y) = (&x[..n], &y[..n]);
        let mx = x.iter().sum::<f64>() / n as f64;
        let my = y.iter().sum::<f64>() / n as f64;
        let cov: f64 = x.iter().zip(y).map(|(a, b)| (a - mx) * (b - my)).sum();
        let vx: f64 = x.iter().map(|a| (a - mx).powi(2)).sum();
        let vy: f64 = y.iter().map(|b| (b - my).powi(2)).sum();
        cov / (vx * vy).sqrt()
    };
    (0..=4)
        .flat_map(|lag| [corr(&ea[lag..], &eb), corr(&ea, &eb[lag..])])
        .fold(f64::MIN, f64::max)
}

fn decode(path: &Path) -> Result<Vec<f32>, DecodeError> {
    let mut src = file::open(path)?;
    let mut out = vec![];
    while let Some(c) = src.next_chunk()? {
        out.extend(c);
    }
    Ok(out)
}

/// Every supported format, made from (or committed from) the same clip.
fn make_all(dir: &Path) -> Vec<PathBuf> {
    let wav = source_wav();
    let samples = read_wav(&wav);
    let mut files = vec![];
    let copy = dir.join("clip.wav");
    fs::copy(&wav, &copy).unwrap();
    files.push(copy);
    let m4a = dir.join("clip.m4a");
    file::encode_aac(&wav, &m4a, Container::M4a).unwrap();
    files.push(m4a);
    let mp4 = dir.join("audio only.mp4");
    file::encode_aac(&wav, &mp4, Container::Mp4).unwrap();
    files.push(mp4);
    // WhatsApp voice notes: 16 kHz mono Opus in Ogg, named .opus or .ogg.
    let opus = dir.join("WhatsApp Ptt 2026-12-10 at 14.03.22.opus");
    write_ogg_opus(&samples, &opus, 16_000, 1);
    files.push(opus);
    let ogg = dir.join("voice.OGG");
    write_ogg_opus(&samples, &ogg, 48_000, 2);
    files.push(ogg);
    for f in [
        "en-libri_000.mp3",
        "en-libri_000-video.mov",
        "en-libri_000-video.mp4",
    ] {
        let to = dir.join(f);
        fs::copy(fixtures().join(f), &to).unwrap();
        files.push(to);
    }
    files
}

#[test]
fn every_supported_format_imports() {
    let tmp = tempfile::tempdir().unwrap();
    let original = read_wav(&source_wav());
    let len_s = original.len() as f64 / SAMPLE_RATE as f64;
    for path in make_all(tmp.path()) {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let info = file::inspect(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(info.file_name, name);
        let d = info
            .duration_s
            .unwrap_or_else(|| panic!("{name}: no duration"));
        assert!((d - len_s).abs() < 0.2, "{name}: duration {d:.2} s");

        let got = decode(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
        let got_s = got.len() as f64 / SAMPLE_RATE as f64;
        assert!(
            (got_s - len_s).abs() < 0.15,
            "{name}: decoded {got_s:.3} s, expected {len_s:.3} s"
        );
        let sim = similarity(&original, &got);
        assert!(sim > 0.9, "{name}: similarity {sim:.3}");
        eprintln!("{name}: {got_s:.2} s, similarity {sim:.3}");
    }
}

/// What the app does: inspect the file first, then decode it all.
fn expect_err(path: &Path, what: &str) -> DecodeError {
    match file::inspect(path).and_then(|_| decode(path)) {
        Ok(s) => panic!("{what}: decoded {} samples instead of failing", s.len()),
        Err(e) => {
            let msg = e.to_string();
            assert!(msg.ends_with('.'), "{what}: {msg}");
            assert!(msg.len() > 20, "{what}: {msg}");
            e
        }
    }
}

/// Deterministic noise bytes.
fn junk(n: usize) -> Vec<u8> {
    let mut x: u32 = 0x1234_5678;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        })
        .collect()
}

#[test]
fn damaged_files_are_refused_clearly() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    for name in ["noise.m4a", "noise.mp3", "noise.wav", "noise.mov"] {
        let p = dir.join(name);
        fs::write(&p, junk(20_000)).unwrap();
        let e = expect_err(&p, name);
        assert!(matches!(e, DecodeError::Damaged(_)), "{name}: {e:?}");
        assert!(e.to_string().contains("may be damaged"), "{name}: {e}");
    }
    let text = dir.join("minutes.wav");
    fs::write(&text, "These are not audio, just words.\n".repeat(100)).unwrap();
    assert!(matches!(expect_err(&text, "text"), DecodeError::Damaged(_)));

    // An AAC file cut short.
    let m4a = dir.join("full.m4a");
    file::encode_aac(&source_wav(), &m4a, Container::M4a).unwrap();
    let bytes = fs::read(&m4a).unwrap();
    let cut = dir.join("cut.m4a");
    fs::write(&cut, &bytes[..bytes.len() * 3 / 10]).unwrap();
    assert!(matches!(
        expect_err(&cut, "cut m4a"),
        DecodeError::Damaged(_)
    ));

    // A voice note with a damaged page: its checksum no longer matches.
    let opus = dir.join("good.opus");
    write_ogg_opus(&read_wav(&source_wav()), &opus, 16_000, 1);
    let mut bytes = fs::read(&opus).unwrap();
    let mid = bytes.len() / 2;
    bytes[mid] ^= 0xFF;
    let bad = dir.join("bad.opus");
    fs::write(&bad, &bytes).unwrap();
    assert!(matches!(
        expect_err(&bad, "bad opus"),
        DecodeError::Damaged(_)
    ));

    // Something else named .opus.
    let fake = dir.join("fake.opus");
    fs::write(&fake, junk(5_000)).unwrap();
    assert!(matches!(
        expect_err(&fake, "fake opus"),
        DecodeError::Damaged(_)
    ));

    for name in ["empty.opus", "empty.m4a"] {
        let p = dir.join(name);
        fs::write(&p, b"").unwrap();
        assert_eq!(expect_err(&p, name), DecodeError::Empty);
    }
    assert!(matches!(
        expect_err(&dir.join("missing.mp3"), "missing"),
        DecodeError::Io(_)
    ));
}

#[test]
fn unsupported_files_are_refused_clearly() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    for name in ["notes.txt", "song.flac", "clip.webm", "README"] {
        let p = dir.join(name);
        fs::write(&p, b"whatever").unwrap();
        let e = expect_err(&p, name);
        assert!(matches!(e, DecodeError::Unsupported(_)), "{name}: {e:?}");
        assert!(e.to_string().contains(".opus"), "{name}: {e}");
    }

    // Ogg holding Vorbis rather than Opus.
    let vorbis = dir.join("music.ogg");
    {
        let mut w = ogg::PacketWriter::new(fs::File::create(&vorbis).unwrap());
        let mut id = b"\x01vorbis".to_vec();
        id.extend([0u8; 23]);
        w.write_packet(id, 7, ogg::PacketWriteEndInfo::EndStream, 0)
            .unwrap();
    }
    let e = expect_err(&vorbis, "vorbis");
    assert_eq!(e, DecodeError::NotOpus("Vorbis".into()));
    assert!(e.to_string().contains("Vorbis"));

    // A video with no sound.
    let silent = dir.join("no-audio.mp4");
    fs::copy(fixtures().join("no-audio.mp4"), &silent).unwrap();
    assert_eq!(expect_err(&silent, "video only"), DecodeError::NoAudio);
}

/// The real AAC encoder and checker, through the storage step.
#[test]
fn compression_is_verified_before_the_wavs_go() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    // 35 s: the clip ten times, so the file's fixed overhead (~24 KB) doesn't dominate.
    let clip = read_wav(&source_wav());
    let long: Vec<f32> = std::iter::repeat_n(clip.iter().copied(), 10)
        .flatten()
        .collect();
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 16_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let wav = dir.join("you.wav");
    let mut w = hound::WavWriter::create(&wav, spec).unwrap();
    for s in &long {
        w.write_sample((s * 32767.0) as i16).unwrap();
    }
    w.finalize().unwrap();
    fs::copy(&wav, dir.join("others.wav")).unwrap();
    let before = fs::metadata(&wav).unwrap().len();
    let out = storage::apply(dir, AudioStorage::Compressed, &RealCodec);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(!wav.exists());
    let after = fs::metadata(dir.join("you.m4a")).unwrap().len();
    assert!(after * 5 < before, "{before} → {after} bytes");
    // The compressed audio still sounds like the original.
    let got = decode(&dir.join("you.m4a")).unwrap();
    assert!(similarity(&long, &got) > 0.9);

    // A WAV the encoder can't take (stereo) is kept, with a warning.
    let stereo = dir.join("audio.wav");
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 16_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(&stereo, spec).unwrap();
    for i in 0..32_000 {
        w.write_sample(((i % 100) * 100) as i16).unwrap();
    }
    w.finalize().unwrap();
    let out = storage::apply(dir, AudioStorage::Compressed, &RealCodec);
    assert_eq!(out.warnings.len(), 1, "{:?}", out.warnings);
    assert!(stereo.exists());
    assert!(!dir.join("audio.m4a").exists());
    assert!(!dir.join("audio.partial.m4a").exists());
}
