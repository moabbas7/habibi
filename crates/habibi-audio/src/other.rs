//! Windows and Linux: not implemented yet.
//!
//! Planned: WASAPI loopback through cpal on Windows (per-process loopback on
//! Windows 10 2004+), and PipeWire / PulseAudio monitor sources on Linux.

use std::sync::Arc;

use crate::{CaptureError, CaptureNotice, CaptureStats, Permission, Sink};

pub fn mic_permission() -> Permission {
    Permission::Unknown
}

pub fn request_mic_permission() -> Permission {
    Permission::Unknown
}

pub fn system_audio_permission() -> Permission {
    Permission::Unknown
}

pub struct Running;

impl Running {
    pub fn stop(self) {}
    pub fn mic_running(&self) -> bool {
        false
    }
    pub fn system_running(&self) -> bool {
        false
    }
}

pub fn start(
    _sink: Sink,
    _stats: Arc<CaptureStats>,
) -> Result<(Running, Vec<CaptureNotice>), CaptureError> {
    Err(CaptureError::Unsupported)
}
