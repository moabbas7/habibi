//! macOS: reading audio and video files with AVFoundation, and writing AAC
//! with AudioToolbox. Both come with macOS, so users install nothing.

use std::ffi::c_void;
use std::path::Path;
use std::time::Duration;

use cidre::arc::Retain;
use cidre::{arc, at, av, cat, cf, ns, objc, os};
use habibi_core::audio::SAMPLE_RATE;
use habibi_core::import::{AudioSource, DecodeError};

fn damaged(e: impl std::fmt::Display) -> DecodeError {
    DecodeError::Damaged(e.to_string())
}

/// The audio of a file AVFoundation can read: .wav, .m4a, .mp3, .mp4, .mov…
/// AVFoundation converts it to 16 kHz mono 32-bit float as it reads.
pub struct AvSource {
    reader: arc::R<av::AssetReader>,
    output: arc::R<av::AssetReaderTrackOutput>,
    duration: Option<f64>,
    // Kept alive while reading.
    _asset: arc::R<av::UrlAsset>,
}

/// The asset's tracks of one media type, waiting for AVFoundation to load them.
fn load_tracks(
    asset: &av::UrlAsset,
    media_type: &av::MediaType,
) -> Result<arc::R<ns::Array<av::asset::Track>>, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    asset.load_tracks_with_media_type_block(media_type, move |tracks, err| {
        let r = match (tracks, err) {
            (Some(t), _) => Ok(t.retained()),
            (None, Some(e)) => Err(e.localized_desc().to_string()),
            (None, None) => Err("no tracks".to_string()),
        };
        let _ = tx.send(r);
    });
    rx.recv_timeout(Duration::from_secs(60))
        .map_err(|_| "the file took too long to open".to_string())?
}

impl AvSource {
    pub fn open(path: &Path) -> Result<Self, DecodeError> {
        let path_str = path
            .to_str()
            .ok_or_else(|| DecodeError::Io("the file's name can't be read".into()))?;
        if !path.is_file() {
            return Err(DecodeError::Io("the file doesn't exist".into()));
        }
        let url = ns::Url::with_fs_path_str(path_str, false);
        let asset =
            av::UrlAsset::with_url(&url, None).ok_or_else(|| damaged("macOS couldn't open it"))?;
        let audio = load_tracks(&asset, av::MediaType::audio()).map_err(damaged)?;
        if audio.is_empty() {
            let has_video =
                load_tracks(&asset, av::MediaType::video()).is_ok_and(|v| !v.is_empty());
            return Err(if has_video {
                DecodeError::NoAudio
            } else {
                damaged("macOS found no audio in it")
            });
        }
        let track = audio.get(0).map_err(|_| damaged("no audio track"))?;

        let format = ns::Number::with_u32(cat::AudioFormat::LINEAR_PCM.0);
        let rate = ns::Number::with_f64(SAMPLE_RATE as f64);
        let channels = ns::Number::with_u32(1);
        let bits = ns::Number::with_u32(32);
        let yes = ns::Number::with_bool(true);
        let no = ns::Number::with_bool(false);
        let settings: arc::R<ns::Dictionary<ns::String, ns::Id>> = ns::Dictionary::with_keys_values(
            &[
                av::audio::all_formats_keys::id(),
                av::audio::all_formats_keys::sample_rate(),
                av::audio::all_formats_keys::number_of_channels(),
                av::audio::linear_pcm_keys::bit_depth(),
                av::audio::linear_pcm_keys::is_float(),
                av::audio::linear_pcm_keys::is_non_interleaved(),
                av::audio::linear_pcm_keys::is_big_endian(),
            ],
            &[
                format.as_id_ref(),
                rate.as_id_ref(),
                channels.as_id_ref(),
                bits.as_id_ref(),
                yes.as_id_ref(),
                no.as_id_ref(),
                no.as_id_ref(),
            ],
        );
        let mut output =
            av::AssetReaderTrackOutput::with_track(&track, Some(&settings)).map_err(damaged)?;
        output.set_always_copies_sample_data(false);
        let mut reader =
            av::AssetReader::with_asset(&asset).map_err(|e| damaged(e.localized_desc()))?;
        reader.add_output(&output).map_err(damaged)?;
        let started = reader.start_reading().map_err(damaged)?;
        if !started {
            let why = reader
                .error()
                .map(|e| e.localized_desc().to_string())
                .unwrap_or_else(|| "macOS couldn't start reading it".into());
            return Err(damaged(why));
        }
        let d = asset.duration();
        let duration = (d.is_valid() && d.is_numeric())
            .then(|| d.as_secs())
            .filter(|s| s.is_finite() && *s > 0.0);
        Ok(Self {
            reader,
            output,
            duration,
            _asset: asset,
        })
    }
}

impl AudioSource for AvSource {
    fn duration_s(&self) -> Option<f64> {
        self.duration
    }

    fn next_chunk(&mut self) -> Result<Option<Vec<f32>>, DecodeError> {
        objc::ar_pool(|| {
            loop {
                let next = self.output.next_sample_buf().map_err(damaged)?;
                let Some(buf) = next else {
                    if self.reader.status() == av::asset::reader::Status::Failed {
                        let why = self
                            .reader
                            .error()
                            .map(|e| e.localized_desc().to_string())
                            .unwrap_or_else(|| "reading stopped part-way".into());
                        return Err(damaged(why));
                    }
                    return Ok(None);
                };
                let Some(block) = buf.data_buf() else {
                    continue;
                };
                let len = block.data_len();
                if len == 0 {
                    continue;
                }
                let mut bytes = vec![0u8; len];
                block.copy_to(0, &mut bytes).map_err(damaged)?;
                let samples: Vec<f32> = bytes
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|b| f32::from_ne_bytes(*b))
                    .collect();
                return Ok(Some(samples));
            }
        })
    }
}

/// The container for AAC audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Container {
    /// `.m4a`, what Habibi keeps.
    M4a,
    /// `.mp4` with audio only (tests use it).
    Mp4,
}

unsafe extern "C" {
    fn ExtAudioFileSetProperty(
        file: *mut c_void,
        prop: u32,
        size: u32,
        data: *const c_void,
    ) -> os::Status;
    fn ExtAudioFileGetProperty(
        file: *mut c_void,
        prop: u32,
        size: *mut u32,
        data: *mut c_void,
    ) -> os::Status;
    fn AudioConverterSetProperty(
        converter: *mut c_void,
        prop: u32,
        size: u32,
        data: *const c_void,
    ) -> os::Status;
}

/// AAC bit rate for 16 kHz mono speech: about 14 MB an hour.
const AAC_BIT_RATE: u32 = 32_000;

fn check(status: os::Status, what: &str) -> Result<(), String> {
    status
        .result()
        .map_err(|e| format!("{what} failed ({e:?})"))
}

/// Encode a 16 kHz mono 16-bit WAV as AAC.
pub fn encode_aac(wav: &Path, out: &Path, container: Container) -> Result<(), String> {
    let mut reader = hound::WavReader::open(wav).map_err(|e| e.to_string())?;
    let spec = reader.spec();
    if spec.channels != 1
        || spec.sample_rate != SAMPLE_RATE
        || spec.bits_per_sample != 16
        || spec.sample_format != hound::SampleFormat::Int
    {
        return Err("expected 16 kHz mono 16-bit audio".into());
    }
    let url = cf::Url::with_path(out, false).ok_or("the output path isn't valid")?;
    let aac = cat::AudioStreamBasicDesc {
        sample_rate: SAMPLE_RATE as f64,
        format: cat::AudioFormat::MPEG4_AAC,
        frames_per_packet: 1024,
        channels_per_frame: 1,
        ..Default::default()
    };
    let file_type = match container {
        Container::M4a => at::audio::FileTypeId::M4A,
        Container::Mp4 => at::audio::FileTypeId::MPEG4,
    };
    let mut file = at::ExtAudioFile::create(
        &url,
        file_type,
        &aac,
        None,
        at::audio::FileFlags::ERASE_FILE,
    )
    .map_err(|e| format!("couldn't create the AAC file ({e:?})"))?;
    let raw: *mut c_void = (&mut *file as *mut at::ExtAudioFile).cast();
    let client = cat::AudioStreamBasicDesc::common_f32(SAMPLE_RATE as f64, 1, true);
    unsafe {
        check(
            ExtAudioFileSetProperty(
                raw,
                at::ExtAudioFilePropId::CLIENT_DATA_FORMAT.0,
                std::mem::size_of::<cat::AudioStreamBasicDesc>() as u32,
                (&client as *const cat::AudioStreamBasicDesc).cast(),
            ),
            "setting the input format",
        )?;
        // The bit rate is set on the encoder, which then needs re-reading.
        let mut converter: *mut c_void = std::ptr::null_mut();
        let mut size = std::mem::size_of::<*mut c_void>() as u32;
        check(
            ExtAudioFileGetProperty(
                raw,
                at::ExtAudioFilePropId::AUDIO_CONVERTER.0,
                &mut size,
                (&mut converter as *mut *mut c_void).cast(),
            ),
            "finding the encoder",
        )?;
        if !converter.is_null() {
            let rate = AAC_BIT_RATE;
            check(
                AudioConverterSetProperty(
                    converter,
                    u32::from_be_bytes(*b"brat"),
                    4,
                    (&rate as *const u32).cast(),
                ),
                "setting the bit rate",
            )?;
            let none: *const c_void = std::ptr::null();
            check(
                ExtAudioFileSetProperty(
                    raw,
                    at::ExtAudioFilePropId::CONVERTER_CFG.0,
                    std::mem::size_of::<*const c_void>() as u32,
                    (&none as *const *const c_void).cast(),
                ),
                "applying the bit rate",
            )?;
        }
    }
    let mut samples = reader.samples::<i16>();
    let mut block: Vec<f32> = Vec::with_capacity(4096);
    loop {
        block.clear();
        for s in samples.by_ref().take(4096) {
            block.push(s.map_err(|e| e.to_string())? as f32 / 32768.0);
        }
        if block.is_empty() {
            break;
        }
        let list = cat::AudioBufList::<1> {
            number_buffers: 1,
            buffers: [cat::AudioBuf {
                number_channels: 1,
                data_bytes_size: (block.len() * 4) as u32,
                data: block.as_mut_ptr().cast(),
            }],
        };
        file.write(block.len() as u32, &list)
            .map_err(|e| format!("writing AAC failed ({e:?})"))?;
    }
    // Dropping the file finishes it (the encoder flushes its last packets).
    drop(file);
    Ok(())
}
