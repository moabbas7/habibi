//! Ogg Opus, as WhatsApp voice notes are (RFC 7845), decoded with libopus
//! straight to 16 kHz mono.

use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use habibi_core::audio::SAMPLE_RATE;
use habibi_core::import::{AudioSource, DecodeError};
use ogg::PacketReader;

/// Opus timestamps (granule positions, pre-skip) count 48 kHz samples.
const OPUS_RATE: u64 = 48_000;
const RATIO: u64 = OPUS_RATE / SAMPLE_RATE as u64;
/// The longest Opus packet is 120 ms.
const MAX_FRAME: usize = SAMPLE_RATE as usize * 120 / 1000;
/// Hand out about half a second at a time.
const CHUNK: usize = SAMPLE_RATE as usize / 2;

pub struct OggOpusSource {
    reader: PacketReader<BufReader<File>>,
    serial: u32,
    decoder: opus::Decoder,
    /// 16 kHz samples still to drop from the start (pre-skip).
    skip: u64,
    /// 16 kHz samples to hand out in all, if the last page says.
    total: Option<u64>,
    emitted: u64,
    gain: f32,
    buf: Vec<f32>,
    ended: bool,
}

fn damaged(e: impl std::fmt::Display) -> DecodeError {
    DecodeError::Damaged(e.to_string())
}

/// What an Ogg stream holds, from its first packet.
fn codec_name(first: &[u8]) -> &'static str {
    if first.starts_with(b"\x01vorbis") {
        "Vorbis"
    } else if first.starts_with(b"\x7fFLAC") || first.starts_with(b"fLaC") {
        "FLAC"
    } else if first.starts_with(b"Speex") {
        "Speex"
    } else if first.starts_with(b"\x80theora") {
        "Theora video, with no"
    } else {
        "an unknown kind of"
    }
}

/// The granule position of the last page in the file: the end of the audio.
fn last_granule(path: &Path) -> Option<u64> {
    let mut f = File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let tail = len.min(64 * 1024);
    f.seek(SeekFrom::Start(len - tail)).ok()?;
    let mut buf = Vec::with_capacity(tail as usize);
    f.read_to_end(&mut buf).ok()?;
    let at = buf.windows(4).rposition(|w| w == b"OggS")?;
    let g = buf.get(at + 6..at + 14)?;
    let g = i64::from_le_bytes(g.try_into().ok()?);
    (g >= 0).then_some(g as u64)
}

impl OggOpusSource {
    pub fn open(path: &Path) -> Result<Self, DecodeError> {
        let file = File::open(path).map_err(|e| DecodeError::Io(e.to_string()))?;
        let mut reader = PacketReader::new(BufReader::new(file));
        let head = reader
            .read_packet()
            .map_err(damaged)?
            .ok_or(DecodeError::Empty)?;
        let h = &head.data;
        if !h.starts_with(b"OpusHead") {
            return Err(DecodeError::NotOpus(codec_name(h).into()));
        }
        if h.len() < 19 {
            return Err(damaged("its Opus header is too short"));
        }
        let channels = h[9];
        let pre_skip = u16::from_le_bytes([h[10], h[11]]) as u64;
        let gain_q8 = i16::from_le_bytes([h[16], h[17]]);
        let mapping = h[18];
        if channels == 0 || channels > 2 || mapping > 1 {
            return Err(DecodeError::Unsupported(format!(
                "an Opus file with {channels} channels, which Habibi can't read yet"
            )));
        }
        let serial = head.stream_serial();
        // The comment header comes next and is not audio.
        let tags = reader
            .read_packet()
            .map_err(damaged)?
            .ok_or_else(|| damaged("it ends after its header"))?;
        if !tags.data.starts_with(b"OpusTags") {
            return Err(damaged("its second packet isn't Opus tags"));
        }
        // libopus mixes a stereo stream down to mono itself.
        let decoder = opus::Decoder::new(SAMPLE_RATE, opus::Channels::Mono).map_err(damaged)?;
        let total = last_granule(path)
            .filter(|&g| g >= pre_skip)
            .map(|g| (g - pre_skip) / RATIO);
        Ok(Self {
            reader,
            serial,
            decoder,
            skip: pre_skip / RATIO,
            total,
            emitted: 0,
            gain: 10f32.powf(gain_q8 as f32 / 256.0 / 20.0),
            buf: Vec::with_capacity(CHUNK + MAX_FRAME),
            ended: false,
        })
    }
}

impl AudioSource for OggOpusSource {
    fn duration_s(&self) -> Option<f64> {
        self.total.map(|t| t as f64 / SAMPLE_RATE as f64)
    }

    fn next_chunk(&mut self) -> Result<Option<Vec<f32>>, DecodeError> {
        let mut frame = [0f32; MAX_FRAME];
        while !self.ended && self.buf.len() < CHUNK {
            let Some(packet) = self.reader.read_packet().map_err(damaged)? else {
                self.ended = true;
                break;
            };
            if packet.stream_serial() != self.serial {
                // Another logical stream (rare in voice notes): not ours.
                continue;
            }
            let n = self
                .decoder
                .decode_float(&packet.data, &mut frame, false)
                .map_err(damaged)?;
            let mut out = &frame[..n];
            if self.skip > 0 {
                let drop = (self.skip as usize).min(out.len());
                out = &out[drop..];
                self.skip -= drop as u64;
            }
            self.buf.extend(out.iter().map(|s| s * self.gain));
            if packet.last_in_stream() {
                self.ended = true;
            }
        }
        // Trim the padding after the last real sample.
        if let Some(total) = self.total {
            let left = total.saturating_sub(self.emitted) as usize;
            if self.buf.len() >= left {
                self.buf.truncate(left);
                self.ended = true;
            }
        }
        if self.buf.is_empty() {
            return Ok(None);
        }
        let take = self.buf.len().min(CHUNK);
        let chunk: Vec<f32> = self.buf.drain(..take).collect();
        self.emitted += chunk.len() as u64;
        Ok(Some(chunk))
    }
}
