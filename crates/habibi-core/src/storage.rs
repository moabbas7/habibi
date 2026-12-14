//! What happens to a meeting's audio after it ends.
//!
//! - **Compressed** (default): each WAV is encoded to AAC in an `.m4a` file
//!   (about 14 MB an hour instead of 115 MB). The WAV is removed only after
//!   the new file has been decoded again and checked: the same length, and
//!   about the same loudness. If anything fails, the WAV stays.
//! - **Wav**: the WAV files are kept as they are.
//! - **Delete**: the audio is removed and only the transcript and notes stay.
//!
//! The choice applies to meetings that end after it is made.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::audio::SAMPLE_RATE;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AudioStorage {
    #[default]
    Compressed,
    Wav,
    Delete,
}

/// A decoded file's length and level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Probe {
    /// 16 kHz frames.
    pub frames: u64,
    /// Root mean square of the samples, 0–1.
    pub rms: f64,
}

/// The encoder and decoder the compression uses. On macOS, AAC through
/// AudioToolbox and AVFoundation (`habibi_audio::file::RealCodec`).
pub trait AudioCodec {
    /// Encode a 16 kHz mono WAV as AAC in an MPEG-4 audio file at `out`.
    fn encode_m4a(&self, wav: &Path, out: &Path) -> Result<(), String>;
    /// Decode a file to 16 kHz mono and measure it.
    fn probe(&self, path: &Path) -> Result<Probe, String>;
}

/// What `apply` did.
#[derive(Debug, Default, PartialEq)]
pub struct Outcome {
    /// Files written (the .m4a files).
    pub compressed: Vec<PathBuf>,
    /// Files removed.
    pub removed: Vec<PathBuf>,
    /// Problems, for a banner. The audio they concern was kept.
    pub warnings: Vec<String>,
}

/// Room for the encoder's priming and padding, plus 0.1 s.
const FRAME_TOLERANCE: u64 = 2112 + SAMPLE_RATE as u64 / 10;
/// Below this level a file counts as silent.
const SILENT_RMS: f64 = 1e-4;
/// The compressed file's level must be within this many dB of the WAV's.
const MAX_LEVEL_CHANGE_DB: f64 = 3.0;

/// The WAV files directly inside a meeting folder.
fn wavs(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("wav")))
        .collect();
    out.sort();
    out
}

/// Length and level of a 16-bit WAV, read in a stream.
pub fn wav_probe(path: &Path) -> Result<Probe, String> {
    let mut r = hound::WavReader::open(path).map_err(|e| e.to_string())?;
    let channels = r.spec().channels.max(1) as u64;
    let mut sum = 0f64;
    let mut n = 0u64;
    for s in r.samples::<i16>() {
        let v = s.map_err(|e| e.to_string())? as f64 / i16::MAX as f64;
        sum += v * v;
        n += 1;
    }
    Ok(Probe {
        frames: n / channels,
        rms: if n == 0 { 0.0 } else { (sum / n as f64).sqrt() },
    })
}

/// Whether a compressed file matches its WAV closely enough to replace it.
pub fn verify(original: Probe, compressed: Probe) -> Result<(), String> {
    if original.frames.abs_diff(compressed.frames) > FRAME_TOLERANCE {
        return Err(format!(
            "the compressed audio is {:.1} s long, the original {:.1} s",
            compressed.frames as f64 / SAMPLE_RATE as f64,
            original.frames as f64 / SAMPLE_RATE as f64
        ));
    }
    let silent = |p: Probe| p.rms < SILENT_RMS;
    if silent(original) && silent(compressed) {
        return Ok(());
    }
    if silent(original) != silent(compressed) {
        return Err("the compressed audio's level doesn't match the original".into());
    }
    let db = 20.0 * (compressed.rms / original.rms).log10();
    if db.abs() > MAX_LEVEL_CHANGE_DB {
        return Err(format!(
            "the compressed audio is {db:+.1} dB louder than the original"
        ));
    }
    Ok(())
}

/// Compress one WAV. The WAV is removed only after the new file is in place
/// and checked; on any error, the partial file is removed and the WAV stays.
fn compress(codec: &dyn AudioCodec, wav: &Path) -> Result<PathBuf, String> {
    let original = wav_probe(wav)?;
    let out = wav.with_extension("m4a");
    // Ends in .m4a, so AVFoundation reads it by its type when it is checked.
    let part = wav.with_extension("partial.m4a");
    let result = (|| {
        let _ = fs::remove_file(&part);
        codec.encode_m4a(wav, &part)?;
        let compressed = codec.probe(&part)?;
        verify(original, compressed)?;
        fs::File::open(&part)
            .and_then(|f| f.sync_all())
            .map_err(|e| e.to_string())?;
        fs::rename(&part, &out).map_err(|e| e.to_string())?;
        if let Some(dir) = out.parent() {
            let _ = fs::File::open(dir).and_then(|d| d.sync_all());
        }
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&part);
        return Err(e);
    }
    fs::remove_file(wav).map_err(|e| e.to_string())?;
    Ok(out)
}

/// Apply the storage choice to a meeting that has ended.
pub fn apply(dir: &Path, policy: AudioStorage, codec: &dyn AudioCodec) -> Outcome {
    let mut outcome = Outcome::default();
    match policy {
        AudioStorage::Wav => {}
        AudioStorage::Compressed => {
            for wav in wavs(dir) {
                // An empty stream (a microphone that was denied, say) holds no
                // audio to compress; it stays as a tiny WAV.
                if wav_probe(&wav).is_ok_and(|p| p.frames == 0) {
                    continue;
                }
                match compress(codec, &wav) {
                    Ok(out) => {
                        outcome.compressed.push(out);
                        outcome.removed.push(wav);
                    }
                    Err(e) => outcome.warnings.push(format!(
                        "{} could not be compressed ({e}), so the original WAV file was kept.",
                        wav.file_name().unwrap_or_default().to_string_lossy()
                    )),
                }
            }
        }
        AudioStorage::Delete => {
            // Only once the transcript is complete.
            if !crate::meeting::is_finished(dir) {
                outcome.warnings.push(
                    "The meeting's audio was kept because its transcript isn't complete.".into(),
                );
                return outcome;
            }
            for wav in wavs(dir) {
                match fs::remove_file(&wav) {
                    Ok(()) => outcome.removed.push(wav),
                    Err(e) => outcome
                        .warnings
                        .push(format!("{} could not be deleted: {e}", wav.display())),
                }
            }
        }
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::StreamKind;
    use crate::meeting::MeetingStore;

    /// "Encodes" by copying the WAV; decodes by reading it back. Optional faults.
    #[derive(Default)]
    struct FakeCodec {
        fail_encode: bool,
        /// Write only the first part of the audio, as a broken encoder might.
        truncate: bool,
        /// Write garbage.
        garble: bool,
    }

    impl AudioCodec for FakeCodec {
        fn encode_m4a(&self, wav: &Path, out: &Path) -> Result<(), String> {
            if self.fail_encode {
                // Leave a partial file behind, as a crash mid-write would.
                fs::write(out, b"partial").unwrap();
                return Err("encoder failed".into());
            }
            if self.garble {
                fs::write(out, b"not audio at all").unwrap();
                return Ok(());
            }
            let mut r = hound::WavReader::open(wav).unwrap();
            let spec = r.spec();
            let samples: Vec<i16> = r.samples::<i16>().map(Result::unwrap).collect();
            let keep = if self.truncate {
                samples.len() / 3
            } else {
                samples.len()
            };
            let mut w = hound::WavWriter::create(out, spec).unwrap();
            for s in &samples[..keep] {
                w.write_sample(*s).unwrap();
            }
            w.finalize().unwrap();
            Ok(())
        }
        fn probe(&self, path: &Path) -> Result<Probe, String> {
            wav_probe(path)
        }
    }

    /// A finished meeting with 3 s of a tone in each stream.
    fn meeting(tmp: &Path) -> PathBuf {
        let store = MeetingStore::new(tmp);
        let mut rec = store.create(chrono::Local::now(), "en", "m").unwrap();
        let tone: Vec<f32> = (0..SAMPLE_RATE * 3)
            .map(|i| 0.3 * (i as f32 * 0.05).sin())
            .collect();
        rec.write_audio(StreamKind::You, &tone).unwrap();
        rec.write_audio(StreamKind::Others, &tone).unwrap();
        rec.finish(3).unwrap()
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }

    #[test]
    fn compressed_replaces_the_wavs_after_checking() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = meeting(tmp.path());
        let out = apply(&dir, AudioStorage::Compressed, &FakeCodec::default());
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        assert_eq!(out.compressed.len(), 2);
        assert_eq!(names(&dir), ["others.m4a", "transcript.md", "you.m4a"]);
    }

    #[test]
    fn keeping_wavs_changes_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = meeting(tmp.path());
        let before = names(&dir);
        let out = apply(&dir, AudioStorage::Wav, &FakeCodec::default());
        assert_eq!(out, Outcome::default());
        assert_eq!(names(&dir), before);
    }

    #[test]
    fn delete_keeps_only_the_transcript() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = meeting(tmp.path());
        let md = fs::read_to_string(dir.join("transcript.md")).unwrap();
        let out = apply(&dir, AudioStorage::Delete, &FakeCodec::default());
        assert!(out.warnings.is_empty());
        assert_eq!(names(&dir), ["transcript.md"]);
        assert_eq!(fs::read_to_string(dir.join("transcript.md")).unwrap(), md);
    }

    #[test]
    fn delete_waits_for_a_finished_transcript() {
        let tmp = tempfile::tempdir().unwrap();
        let store = MeetingStore::new(tmp.path());
        let rec = store.create(chrono::Local::now(), "en", "m").unwrap();
        let dir = rec.dir().to_path_buf();
        // Still recording: no duration in the front matter yet.
        let out = apply(&dir, AudioStorage::Delete, &FakeCodec::default());
        assert_eq!(out.warnings.len(), 1);
        assert!(names(&dir).contains(&"you.wav".to_string()));
        drop(rec);
    }

    #[test]
    fn a_failed_compression_never_deletes_the_wavs() {
        for codec in [
            FakeCodec {
                fail_encode: true,
                ..Default::default()
            },
            FakeCodec {
                truncate: true,
                ..Default::default()
            },
            FakeCodec {
                garble: true,
                ..Default::default()
            },
        ] {
            let tmp = tempfile::tempdir().unwrap();
            let dir = meeting(tmp.path());
            let wav_before = fs::read(dir.join("you.wav")).unwrap();
            let out = apply(&dir, AudioStorage::Compressed, &codec);
            assert_eq!(out.warnings.len(), 2, "{:?}", out.warnings);
            assert!(out.warnings[0].contains("original WAV file was kept"));
            assert!(out.removed.is_empty());
            // The WAVs are untouched and no partial or compressed file is left.
            assert_eq!(names(&dir), ["others.wav", "transcript.md", "you.wav"]);
            assert_eq!(fs::read(dir.join("you.wav")).unwrap(), wav_before);
        }
    }

    #[test]
    fn verification_rules() {
        let p = |frames, rms| Probe { frames, rms };
        assert!(verify(p(48_000, 0.2), p(48_000 + 2112, 0.21)).is_ok());
        assert!(verify(p(48_000, 0.2), p(30_000, 0.2)).is_err());
        assert!(verify(p(48_000, 0.2), p(48_000, 0.05)).is_err());
        assert!(verify(p(48_000, 0.0), p(48_000, 0.00001)).is_ok());
        assert!(verify(p(48_000, 0.0), p(48_000, 0.3)).is_err());
    }
}
