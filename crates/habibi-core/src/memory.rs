//! Free memory and memory pressure, for the "low memory" warning.
//!
//! On an 8 GB Mac with a browser open there is often only ~1.5 GB to spare, and
//! the English speech model needs about that much. The app warns (it does not
//! refuse) when memory looks too tight.

use serde::Serialize;

/// macOS memory-pressure level, as Activity Monitor shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Pressure {
    Normal,
    Warn,
    Critical,
    Unknown,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct MemoryStatus {
    pub available_bytes: u64,
    pub total_bytes: u64,
    pub pressure: Pressure,
}

/// Peak memory of the English model measured in research (docs/research.md §4).
pub const PARAKEET_PEAK_BYTES: u64 = 1_550_000_000;

/// Warn below this much available memory before loading a speech model.
pub const LOW_MEMORY_BYTES: u64 = 2_000_000_000;

pub fn current() -> MemoryStatus {
    let (available_bytes, total_bytes) = match sysinfo::System::new() {
        Ok(mut s) => {
            s.refresh_memory_specifics(sysinfo::MemoryRefreshKind::nothing().with_ram());
            (s.available_memory(), s.total_memory())
        }
        Err(_) => (0, 0),
    };
    MemoryStatus {
        available_bytes,
        total_bytes,
        pressure: pressure(),
    }
}

#[cfg(target_os = "macos")]
fn pressure() -> Pressure {
    let mut level: libc::c_int = 0;
    let mut size = std::mem::size_of::<libc::c_int>();
    let name = c"kern.memorystatus_vm_pressure_level";
    // SAFETY: the name is NUL-terminated and the output buffer is an int of the size given.
    let r = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            (&mut level as *mut libc::c_int).cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    if r != 0 {
        return Pressure::Unknown;
    }
    match level {
        1 => Pressure::Normal,
        2 => Pressure::Warn,
        4 => Pressure::Critical,
        _ => Pressure::Unknown,
    }
}

#[cfg(not(target_os = "macos"))]
fn pressure() -> Pressure {
    Pressure::Unknown
}

/// The warning to show before loading a model, if any.
pub fn low_memory_warning(status: &MemoryStatus, threshold: u64) -> Option<String> {
    let tight = status.available_bytes > 0 && status.available_bytes < threshold;
    let pressured = matches!(status.pressure, Pressure::Warn | Pressure::Critical);
    if tight || pressured {
        Some(format!(
            "Low memory: about {} free, and transcription needs about {}. Close some apps (a web browser frees the most) for reliable transcription.",
            crate::models::gb(status.available_bytes),
            crate::models::gb(PARAKEET_PEAK_BYTES),
        ))
    } else {
        None
    }
}

/// The warning to show during a recording, if any. Only critical pressure counts,
/// so the banner doesn't flicker during normal use.
pub fn recording_warning(status: &MemoryStatus) -> Option<String> {
    (status.pressure == Pressure::Critical).then(|| {
        "Memory is critically low. Transcription may slow down or stop: close other apps if you can.".to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(avail: u64, p: Pressure) -> MemoryStatus {
        MemoryStatus {
            available_bytes: avail,
            total_bytes: 8_000_000_000,
            pressure: p,
        }
    }

    #[test]
    fn warns_when_tight_or_pressured() {
        assert!(
            low_memory_warning(&st(1_000_000_000, Pressure::Normal), LOW_MEMORY_BYTES).is_some()
        );
        assert!(low_memory_warning(&st(4_000_000_000, Pressure::Warn), LOW_MEMORY_BYTES).is_some());
        assert!(
            low_memory_warning(&st(4_000_000_000, Pressure::Normal), LOW_MEMORY_BYTES).is_none()
        );
        assert!(recording_warning(&st(4_000_000_000, Pressure::Critical)).is_some());
        assert!(recording_warning(&st(1_000_000_000, Pressure::Warn)).is_none());
    }

    #[test]
    fn reads_this_machine() {
        let s = current();
        assert!(s.total_bytes > 0);
    }
}
