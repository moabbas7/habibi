//! Helpers shared by the import tests.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

use habibi_core::audio::SAMPLE_RATE;

pub fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../habibi-core/tests/fixtures")
}

pub fn source_wav() -> PathBuf {
    fixtures().join("en-libri_000.wav")
}

pub fn read_wav(path: &Path) -> Vec<f32> {
    hound::WavReader::open(path)
        .unwrap()
        .samples::<i16>()
        .map(|s| s.unwrap() as f32 / 32768.0)
        .collect()
}

/// Write Ogg Opus as WhatsApp does (RFC 7845), from 16 kHz mono samples.
/// `rate` and `channels` are the encoder's input: 16 kHz mono like WhatsApp,
/// or 48 kHz stereo to check the mixdown.
pub fn write_ogg_opus(samples: &[f32], out: &Path, rate: u32, channels: u8) {
    let up = (rate / SAMPLE_RATE) as usize;
    let input: Vec<f32> = samples
        .iter()
        .flat_map(|&s| std::iter::repeat_n(s, up * channels as usize))
        .collect();
    let ch = if channels == 2 {
        opus::Channels::Stereo
    } else {
        opus::Channels::Mono
    };
    let mut enc = opus::Encoder::new(rate, ch, opus::Application::Voip).unwrap();
    let to48 = |n: u64| n * 48_000 / rate as u64;
    let pre_skip = to48(enc.get_lookahead().unwrap() as u64);
    let mut w = ogg::PacketWriter::new(fs::File::create(out).unwrap());
    let serial = 0x4861_6269;
    let mut head = b"OpusHead".to_vec();
    head.push(1);
    head.push(channels);
    head.extend((pre_skip as u16).to_le_bytes());
    head.extend(rate.to_le_bytes());
    head.extend(0i16.to_le_bytes());
    head.push(0);
    w.write_packet(head, serial, ogg::PacketWriteEndInfo::EndPage, 0)
        .unwrap();
    let mut tags = b"OpusTags".to_vec();
    tags.extend(6u32.to_le_bytes());
    tags.extend(b"habibi");
    tags.extend(0u32.to_le_bytes());
    w.write_packet(tags, serial, ogg::PacketWriteEndInfo::EndPage, 0)
        .unwrap();
    let frame = (rate / 50) as usize * channels as usize; // 20 ms
    let frames_total = input.len() / channels as usize;
    let chunks: Vec<&[f32]> = input.chunks(frame).collect();
    let mut done = 0u64;
    for (i, c) in chunks.iter().enumerate() {
        let mut buf = c.to_vec();
        buf.resize(frame, 0.0);
        let packet = enc.encode_vec_float(&buf, 4000).unwrap();
        done += (c.len() / channels as usize) as u64;
        let last = i + 1 == chunks.len();
        let granule = pre_skip + to48(if last { frames_total as u64 } else { done });
        let end = if last {
            ogg::PacketWriteEndInfo::EndStream
        } else {
            ogg::PacketWriteEndInfo::NormalPacket
        };
        w.write_packet(packet, serial, end, granule).unwrap();
    }
}
