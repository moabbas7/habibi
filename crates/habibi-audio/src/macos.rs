//! macOS capture.
//!
//! - Microphone: Core Audio through `cpal`, after checking (and if needed
//!   asking for) microphone permission with AVFoundation.
//! - System audio: a Core Audio *process tap* (macOS 14.2+) on all processes,
//!   read through a private aggregate device. It needs only the
//!   "System Audio Recording" permission, not Screen Recording.
//!
//! Neither cpal streams nor Core Audio objects may move between threads, so
//! both live on one capture thread until stop.

use std::sync::Arc;
use std::sync::mpsc;
use std::thread::JoinHandle;

use cidre::{av, blocks, cat, cf, core_audio as ca, ns, os};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use habibi_core::audio::StreamKind;

use crate::{
    CaptureError, CaptureNotice, CaptureStats, Converter, MIC_SETTINGS_URL, Permission,
    SYSTEM_AUDIO_SETTINGS_URL, Sink,
};

// ---------- permissions ----------

pub fn mic_permission() -> Permission {
    match av::CaptureDevice::authorization_status_for_media_type(av::MediaType::audio()) {
        Ok(av::AuthorizationStatus::Authorized) => Permission::Granted,
        Ok(av::AuthorizationStatus::Denied) => Permission::Denied,
        Ok(av::AuthorizationStatus::Restricted) => Permission::Restricted,
        Ok(av::AuthorizationStatus::NotDetermined) => Permission::NotDetermined,
        Err(_) => Permission::Unknown,
    }
}

pub fn request_mic_permission() -> Permission {
    let current = mic_permission();
    if current != Permission::NotDetermined {
        return current;
    }
    let (tx, rx) = mpsc::channel::<bool>();
    let mut block = blocks::SendBlock::new1(move |granted: bool| {
        let _ = tx.send(granted);
    });
    if av::CaptureDevice::request_access_for_media_type_ch(av::MediaType::audio(), &mut block)
        .is_err()
    {
        return Permission::Unknown;
    }
    // The user may take a while to answer the prompt.
    match rx.recv_timeout(std::time::Duration::from_secs(300)) {
        Ok(true) => Permission::Granted,
        Ok(false) => Permission::Denied,
        Err(_) => mic_permission(),
    }
}

/// System audio recording permission, read with the TCC preflight call that
/// macOS itself uses. It is not public API, so it is looked up at run time and
/// treated as unknown if it isn't there.
pub fn system_audio_permission() -> Permission {
    type Preflight =
        unsafe extern "C" fn(service: *const cf::String, options: *const std::ffi::c_void) -> i32;
    static PREFLIGHT: std::sync::OnceLock<Option<Preflight>> = std::sync::OnceLock::new();
    let f = PREFLIGHT.get_or_init(|| {
        // SAFETY: dlopen/dlsym with NUL-terminated names; the symbol, if present,
        // has the C signature declared above.
        unsafe {
            let lib = libc::dlopen(
                c"/System/Library/PrivateFrameworks/TCC.framework/Versions/A/TCC".as_ptr(),
                libc::RTLD_LAZY,
            );
            if lib.is_null() {
                return None;
            }
            let sym = libc::dlsym(lib, c"TCCAccessPreflight".as_ptr());
            if sym.is_null() {
                None
            } else {
                Some(std::mem::transmute::<*mut libc::c_void, Preflight>(sym))
            }
        }
    });
    let Some(f) = f else {
        return Permission::Unknown;
    };
    let service = cf::String::from_str("kTCCServiceAudioCapture");
    // SAFETY: a valid CFString and no options.
    match unsafe { f(&*service, std::ptr::null()) } {
        0 => Permission::Granted,
        1 => Permission::Denied,
        _ => Permission::NotDetermined,
    }
}

/// macOS version as (major, minor).
fn macos_version() -> (u32, u32) {
    let mut buf = [0u8; 32];
    let mut len = buf.len();
    // SAFETY: NUL-terminated name, buffer and length match.
    let r = unsafe {
        libc::sysctlbyname(
            c"kern.osproductversion".as_ptr(),
            buf.as_mut_ptr().cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if r != 0 {
        return (0, 0);
    }
    let s = String::from_utf8_lossy(&buf[..len.saturating_sub(1)]).into_owned();
    let mut parts = s.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0))
}

// ---------- capture ----------

pub struct Running {
    stop: Option<mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
    mic: bool,
    system: bool,
}

impl Running {
    pub fn stop(mut self) {
        self.shutdown();
    }

    pub fn mic_running(&self) -> bool {
        self.mic
    }

    pub fn system_running(&self) -> bool {
        self.system
    }

    fn shutdown(&mut self) {
        self.stop.take();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct Started {
    mic: bool,
    system: bool,
    notices: Vec<CaptureNotice>,
}

pub fn start(
    sink: Sink,
    stats: Arc<CaptureStats>,
) -> Result<(Running, Vec<CaptureNotice>), CaptureError> {
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let (ready_tx, ready_rx) = mpsc::channel::<Started>();
    let thread = std::thread::Builder::new()
        .name("habibi-capture".into())
        .spawn(move || {
            let mut notices = vec![];
            let mic = start_mic(sink.clone(), stats.clone())
                .map_err(|n| notices.push(n))
                .ok();
            let system = start_system(sink, stats).map_err(|n| notices.push(n)).ok();
            let _ = ready_tx.send(Started {
                mic: mic.is_some(),
                system: system.is_some(),
                notices,
            });
            // Keep the streams alive until stop (the sender is dropped).
            let _ = stop_rx.recv();
            drop(system);
            drop(mic);
        })
        .map_err(|e| CaptureError::Mic(e.to_string()))?;

    let started = ready_rx
        .recv()
        .map_err(|_| CaptureError::Mic("The audio capture thread stopped unexpectedly.".into()))?;
    let running = Running {
        stop: Some(stop_tx),
        thread: Some(thread),
        mic: started.mic,
        system: started.system,
    };
    if !started.mic && !started.system {
        let msg = started
            .notices
            .iter()
            .map(|n| n.message.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        drop(running);
        return Err(CaptureError::Mic(msg));
    }
    Ok((running, started.notices))
}

fn mic_notice(message: impl Into<String>, settings: bool) -> CaptureNotice {
    CaptureNotice {
        stream: StreamKind::You,
        message: message.into(),
        settings_url: settings.then(|| MIC_SETTINGS_URL.to_string()),
    }
}

fn system_notice(message: impl Into<String>, settings: bool) -> CaptureNotice {
    CaptureNotice {
        stream: StreamKind::Others,
        message: message.into(),
        settings_url: settings.then(|| SYSTEM_AUDIO_SETTINGS_URL.to_string()),
    }
}

fn start_mic(sink: Sink, stats: Arc<CaptureStats>) -> Result<cpal::Stream, CaptureNotice> {
    match request_mic_permission() {
        Permission::Granted | Permission::Unknown => {}
        Permission::Denied | Permission::NotDetermined => {
            return Err(mic_notice(
                "Habibi can't hear your microphone, so your own voice won't be transcribed. Allow Habibi under Privacy & Security → Microphone, then start a new recording.",
                true,
            ));
        }
        Permission::Restricted => {
            return Err(mic_notice(
                "Microphone access is blocked on this Mac by a device policy, so your own voice won't be transcribed.",
                false,
            ));
        }
    }
    let host = cpal::default_host();
    let device = host.default_input_device().ok_or_else(|| {
        mic_notice(
            "No microphone was found. Connect one, then start a new recording.",
            false,
        )
    })?;
    let config = device
        .default_input_config()
        .map_err(|e| mic_notice(format!("The microphone could not be opened: {e}"), false))?;
    let rate = config.sample_rate();
    let channels = config.channels() as usize;
    let format = config.sample_format();
    let mut conv = Converter::new(StreamKind::You, rate, channels, sink, stats);
    let err_fn = |e: cpal::Error| log::warn!("microphone stream error: {e}");
    let stream_config: cpal::StreamConfig = config.into();
    let stream = match format {
        cpal::SampleFormat::F32 => device.build_input_stream(
            stream_config,
            move |data: &[f32], _: &_| conv.push(data),
            err_fn,
            None,
        ),
        cpal::SampleFormat::I16 => {
            let mut buf = Vec::new();
            device.build_input_stream(
                stream_config,
                move |data: &[i16], _: &_| {
                    buf.clear();
                    buf.extend(data.iter().map(|&s| s as f32 / i16::MAX as f32));
                    conv.push(&buf)
                },
                err_fn,
                None,
            )
        }
        cpal::SampleFormat::I32 => {
            let mut buf = Vec::new();
            device.build_input_stream(
                stream_config,
                move |data: &[i32], _: &_| {
                    buf.clear();
                    buf.extend(data.iter().map(|&s| s as f32 / i32::MAX as f32));
                    conv.push(&buf)
                },
                err_fn,
                None,
            )
        }
        other => {
            return Err(mic_notice(
                format!("The microphone uses an unsupported sample format ({other})."),
                false,
            ));
        }
    }
    .map_err(|e| mic_notice(format!("The microphone could not be opened: {e}"), false))?;
    stream
        .play()
        .map_err(|e| mic_notice(format!("The microphone could not be started: {e}"), false))?;
    Ok(stream)
}

/// Everything that must stay alive while system audio is captured, in drop order.
struct SystemTap {
    _started: ca::hardware::StartedDevice<ca::AggregateDevice>,
    _ctx: Box<TapCtx>,
    _tap: ca::TapGuard,
}

struct TapCtx {
    conv: Converter,
    interleaved: bool,
    scratch: Vec<f32>,
}

extern "C" fn tap_proc(
    _device: ca::Device,
    _now: &cat::AudioTimeStamp,
    input: &cat::AudioBufList<1>,
    _input_time: &cat::AudioTimeStamp,
    _output: &mut cat::AudioBufList<1>,
    _output_time: &cat::AudioTimeStamp,
    ctx: Option<&mut TapCtx>,
) -> os::Status {
    let Some(ctx) = ctx else {
        return Default::default();
    };
    if input.number_buffers == 0 {
        return Default::default();
    }
    let buf = input.buffers[0];
    if buf.data.is_null() || buf.data_bytes_size == 0 {
        return Default::default();
    }
    let n = buf.data_bytes_size as usize / std::mem::size_of::<f32>();
    // SAFETY: Core Audio hands us `data_bytes_size` bytes of f32 samples that stay
    // valid for the duration of this callback.
    let samples = unsafe { std::slice::from_raw_parts(buf.data as *const f32, n) };
    if ctx.interleaved || buf.number_channels <= 1 {
        ctx.conv.push(samples);
    } else {
        ctx.scratch.clear();
        ctx.scratch.extend_from_slice(samples);
        ctx.conv.push(&ctx.scratch);
    }
    Default::default()
}

fn start_system(sink: Sink, stats: Arc<CaptureStats>) -> Result<SystemTap, CaptureNotice> {
    let (major, minor) = macos_version();
    if (major, minor) < (14, 2) && major != 0 {
        return Err(system_notice(
            format!(
                "Recording other people's audio needs macOS 14.2 or later (this Mac has {major}.{minor}). Only your microphone will be recorded."
            ),
            false,
        ));
    }
    if system_audio_permission() == Permission::Denied {
        return Err(system_notice(
            "Habibi isn't allowed to record system audio, so other people in the call won't be transcribed. Allow Habibi under Privacy & Security → Screen & System Audio Recording (System Audio Recording Only), then start a new recording.",
            true,
        ));
    }
    let fail = |what: &str, e: os::Error| {
        system_notice(
            format!(
                "System audio could not be recorded ({what} failed: {e:?}). Only your microphone will be recorded."
            ),
            false,
        )
    };

    let output =
        ca::System::default_output_device().map_err(|e| fail("finding the output device", e))?;
    let output_uid = output
        .uid()
        .map_err(|e| fail("reading the output device", e))?;

    // A mono tap of everything the Mac plays. Creating it shows the permission prompt
    // the first time.
    let mut desc = ca::TapDesc::with_mono_global_tap_excluding_processes(&ns::Array::new());
    desc.set_private(true);
    let tap = desc
        .create_process_tap()
        .map_err(|e| fail("creating the audio tap", e))?;
    let tap_uid = tap.uid().map_err(|e| fail("reading the audio tap", e))?;
    let asbd = tap.asbd().map_err(|e| fail("reading the tap format", e))?;
    if !asbd.format_flags.contains(cat::AudioFormatFlags::IS_FLOAT) {
        return Err(system_notice(
            "System audio uses an unexpected format and can't be recorded. Only your microphone will be recorded.",
            false,
        ));
    }
    let interleaved = !asbd
        .format_flags
        .contains(cat::AudioFormatFlags::IS_NON_INTERLEAVED);

    use ca::aggregate_device_keys as agg;
    use ca::sub_device_keys as sub;
    let sub_device = cf::DictionaryOf::with_keys_values(&[sub::uid()], &[output_uid.as_type_ref()]);
    let sub_tap = cf::DictionaryOf::with_keys_values(&[sub::uid()], &[tap_uid.as_type_ref()]);
    let agg_uid = cf::Uuid::new().to_cf_string();
    let dict = cf::DictionaryOf::with_keys_values(
        &[
            agg::is_private(),
            agg::is_stacked(),
            agg::tap_auto_start(),
            agg::name(),
            agg::main_sub_device(),
            agg::uid(),
            agg::sub_device_list(),
            agg::tap_list(),
        ],
        &[
            cf::Boolean::value_true().as_type_ref(),
            cf::Boolean::value_false(),
            // Don't make start wait for the first sound.
            cf::Boolean::value_false(),
            cf::str!(c"Habibi system audio"),
            &output_uid,
            &agg_uid,
            &cf::ArrayOf::from_slice(&[sub_device.as_ref()]),
            &cf::ArrayOf::from_slice(&[sub_tap.as_ref()]),
        ],
    );
    let device = ca::AggregateDevice::with_desc(&dict)
        .map_err(|e| fail("creating the capture device", e))?;

    let mut ctx = Box::new(TapCtx {
        conv: Converter::new(
            StreamKind::Others,
            asbd.sample_rate as u32,
            if interleaved {
                asbd.channels_per_frame as usize
            } else {
                1
            },
            sink,
            stats,
        ),
        interleaved,
        scratch: Vec::new(),
    });
    let proc_id = device
        .create_io_proc_id(tap_proc, Some(&mut *ctx))
        .map_err(|e| fail("connecting to the capture device", e))?;
    let started =
        ca::device_start(device, Some(proc_id)).map_err(|e| fail("starting system audio", e))?;
    Ok(SystemTap {
        _started: started,
        _ctx: ctx,
        _tap: tap,
    })
}
