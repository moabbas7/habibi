//! Reading audio files for import, and compressing a meeting's WAV files.
//!
//! - **Ogg Opus** (`.opus`, `.ogg`: WhatsApp voice notes) is decoded here, with
//!   the `ogg` crate and libopus (linked statically). It works on every platform.
//! - **Everything else** (`.wav`, `.m4a`, `.mp3`, and the sound of `.mp4` and
//!   `.mov` videos) is read through AVFoundation on macOS, which also converts
//!   it to 16 kHz mono.
//! - **Compression** writes AAC in an `.m4a` file through AudioToolbox.
//!
//! No ffmpeg or other program is needed. The decoder is chosen by the file's
//! content, not its name; the name only decides which files are accepted.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use habibi_core::audio::SAMPLE_RATE;
use habibi_core::import::{AudioSource, DecodeError, check_extension};
use habibi_core::storage::{AudioCodec, Probe};

mod ogg_opus;
pub use ogg_opus::OggOpusSource;

#[cfg(target_os = "macos")]
mod apple;
#[cfg(target_os = "macos")]
pub use apple::{AvSource, Container, encode_aac};

/// What `inspect` reports about a file before it is imported.
#[derive(Debug, Clone, serde::Serialize)]
pub struct FileInfo {
    pub file_name: String,
    pub duration_s: Option<f64>,
}

/// Open a file for import: 16 kHz mono, a chunk at a time.
pub fn open(path: &Path) -> Result<Box<dyn AudioSource>, DecodeError> {
    check_extension(path)?;
    let mut head = [0u8; 4];
    let n = File::open(path)
        .and_then(|mut f| {
            let mut n = 0;
            while n < head.len() {
                let k = f.read(&mut head[n..])?;
                if k == 0 {
                    break;
                }
                n += k;
            }
            Ok(n)
        })
        .map_err(|e| DecodeError::Io(e.to_string()))?;
    if n == 0 {
        return Err(DecodeError::Empty);
    }
    if n == 4 && &head == b"OggS" {
        return Ok(Box::new(OggOpusSource::open(path)?));
    }
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if ext == "ogg" || ext == "opus" {
        return Err(DecodeError::Damaged(format!(
            "it doesn't start like an Ogg file, as a .{ext} file should"
        )));
    }
    open_platform(path)
}

#[cfg(target_os = "macos")]
fn open_platform(path: &Path) -> Result<Box<dyn AudioSource>, DecodeError> {
    Ok(Box::new(AvSource::open(path)?))
}

#[cfg(not(target_os = "macos"))]
fn open_platform(path: &Path) -> Result<Box<dyn AudioSource>, DecodeError> {
    Err(DecodeError::Unsupported(format!(
        "{} (only Ogg Opus can be imported on this platform so far)",
        path.display()
    )))
}

/// Less audio than this is not a recording: a damaged file (an MP3 decoder
/// finds "frames" even in noise) or an empty one.
const MIN_AUDIO: usize = SAMPLE_RATE as usize / 10;

/// Check a file can be imported, before choosing its language: it opens,
/// and at least its first tenth of a second decodes.
pub fn inspect(path: &Path) -> Result<FileInfo, DecodeError> {
    let mut src = open(path)?;
    let duration_s = src.duration_s();
    let mut got = 0;
    while got < MIN_AUDIO {
        match src.next_chunk()? {
            Some(c) => got += c.len(),
            None if got == 0 => return Err(DecodeError::Empty),
            None => {
                return Err(DecodeError::Damaged(
                    "hardly any audio could be read from it".into(),
                ));
            }
        }
    }
    Ok(FileInfo {
        file_name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        duration_s,
    })
}

/// Decode a whole source and measure it.
fn measure(src: &mut dyn AudioSource) -> Result<Probe, DecodeError> {
    let mut frames = 0u64;
    let mut sum = 0f64;
    while let Some(chunk) = src.next_chunk()? {
        frames += chunk.len() as u64;
        sum += chunk.iter().map(|&s| (s as f64) * (s as f64)).sum::<f64>();
    }
    Ok(Probe {
        frames,
        rms: if frames == 0 {
            0.0
        } else {
            (sum / frames as f64).sqrt()
        },
    })
}

/// Decode a whole file and measure it.
pub fn probe(path: &Path) -> Result<Probe, DecodeError> {
    measure(open(path)?.as_mut())
}

/// The real encoder and decoder for `habibi_core::storage`.
pub struct RealCodec;

impl AudioCodec for RealCodec {
    #[cfg(target_os = "macos")]
    fn encode_m4a(&self, wav: &Path, out: &Path) -> Result<(), String> {
        encode_aac(wav, out, Container::M4a)
    }

    #[cfg(not(target_os = "macos"))]
    fn encode_m4a(&self, _wav: &Path, _out: &Path) -> Result<(), String> {
        Err("compression isn't available on this platform yet".into())
    }

    fn probe(&self, path: &Path) -> Result<Probe, String> {
        // Read as AAC whatever its name, so the check never takes another path.
        #[cfg(target_os = "macos")]
        let result = AvSource::open(path).and_then(|mut src| measure(&mut src));
        #[cfg(not(target_os = "macos"))]
        let result = probe(path);
        result.map_err(|e| e.to_string())
    }
}
