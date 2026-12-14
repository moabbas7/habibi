//! Habibi's Tauri layer: commands and events over `habibi-core` and `habibi-audio`.
//!
//! Nothing here talks to the network except the model download, which goes
//! through `ModelManager` and its fixed list of hosts.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use habibi_audio::{Capture, CaptureNotice, Permission, SYSTEM_AUDIO_SETTINGS_URL};
use habibi_core::engine::{ModelSlot, ParakeetEngine, SpeechEngine};
use habibi_core::meeting::{MeetingDetail, MeetingStore, MeetingSummary};
use habibi_core::memory;
use habibi_core::models::{CancelFlag, ModelManager, ModelSpec, catalogue};
use habibi_core::pipeline::{PipelineConfig, PipelineEvent};
use habibi_core::session::Session;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_opener::OpenerExt;

/// Unload the speech model this long after a recording ends.
const UNLOAD_AFTER: Duration = Duration::from_secs(60);
/// Speech threads: half the M1's performance cores, so the UI stays smooth.
const ASR_THREADS: i32 = 2;

struct Active {
    session: Session,
    capture: Capture,
    monitor_stop: Arc<AtomicBool>,
}

struct AppState {
    meetings: MeetingStore,
    models: Arc<ModelManager>,
    slot: ModelSlot,
    recording: Mutex<Option<Active>>,
    download: Mutex<Option<CancelFlag>>,
    /// Bumped on every recording start, so a pending unload can tell it is stale.
    generation: AtomicU64,
    /// True while a recording is starting (the model may be loading).
    starting: AtomicBool,
}

/// Clears `starting` however start_recording returns.
struct StartingGuard<'a>(&'a AtomicBool);

impl Drop for StartingGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// A message for the banner area.
#[derive(Debug, Clone, Serialize)]
struct Notice {
    /// "error", "warning" or "info".
    level: &'static str,
    message: String,
    settings_url: Option<String>,
}

impl From<CaptureNotice> for Notice {
    fn from(n: CaptureNotice) -> Self {
        Notice {
            level: "warning",
            message: n.message,
            settings_url: n.settings_url,
        }
    }
}

fn notify(
    app: &AppHandle,
    level: &'static str,
    message: impl Into<String>,
    settings_url: Option<String>,
) {
    let _ = app.emit(
        "notice",
        Notice {
            level,
            message: message.into(),
            settings_url,
        },
    );
}

fn speech_models() -> [ModelSpec; 2] {
    [catalogue::parakeet_en(), catalogue::silero_vad()]
}

#[derive(Serialize)]
struct Credit {
    name: String,
    licence: String,
    credit: String,
}

#[derive(Serialize)]
struct AppInfo {
    version: &'static str,
    meetings_dir: PathBuf,
    models_dir: PathBuf,
    credits: Vec<Credit>,
}

#[tauri::command]
fn app_info(state: State<'_, AppState>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        meetings_dir: state.meetings.root().to_path_buf(),
        models_dir: state.models.root().to_path_buf(),
        credits: catalogue::all()
            .into_iter()
            .map(|m| Credit {
                name: m.display_name,
                licence: m.licence,
                credit: m.credit,
            })
            .collect(),
    }
}

#[derive(Serialize)]
struct ModelStatus {
    installed: bool,
    remaining_bytes: u64,
    total_bytes: u64,
    downloading: bool,
}

#[tauri::command]
fn model_status(state: State<'_, AppState>) -> ModelStatus {
    let specs = speech_models();
    ModelStatus {
        installed: specs.iter().all(|s| state.models.is_installed(s)),
        remaining_bytes: specs.iter().map(|s| state.models.remaining_bytes(s)).sum(),
        total_bytes: specs.iter().map(|s| s.total_size()).sum(),
        downloading: state.download.lock().unwrap().is_some(),
    }
}

#[derive(Clone, Serialize)]
struct DownloadProgress {
    bytes_done: u64,
    bytes_total: u64,
}

/// Download the English speech models (resuming any earlier attempt).
#[tauri::command]
async fn download_models(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let cancel = {
        let mut d = state.download.lock().unwrap();
        if d.is_some() {
            return Err("A download is already running.".into());
        }
        let c = CancelFlag::default();
        *d = Some(c.clone());
        c
    };
    let specs = speech_models();
    let total: u64 = specs.iter().map(|s| s.total_size()).sum();
    let result = async {
        // Check there is room for everything before fetching anything.
        state
            .models
            .check_disk_all(&specs)
            .map_err(|e| e.to_string())?;
        let mut done_before = 0;
        for spec in &specs {
            let base = done_before;
            state
                .models
                .ensure(spec, &cancel, |p| {
                    let _ = app.emit(
                        "model-progress",
                        DownloadProgress {
                            bytes_done: base + p.bytes_done,
                            bytes_total: total,
                        },
                    );
                })
                .await
                .map_err(|e| e.to_string())?;
            done_before += spec.total_size();
        }
        Ok::<(), String>(())
    }
    .await;
    *state.download.lock().unwrap() = None;
    result
}

#[tauri::command]
fn cancel_download(state: State<'_, AppState>) {
    if let Some(c) = state.download.lock().unwrap().as_ref() {
        c.cancel();
    }
}

#[derive(Serialize)]
struct MemoryCheck {
    status: memory::MemoryStatus,
    warning: Option<String>,
}

#[tauri::command]
fn memory_check(state: State<'_, AppState>) -> MemoryCheck {
    let status = memory::current();
    // Once the model is loaded its memory is already counted in "used".
    let warning = if state.slot.loaded().is_some() {
        memory::recording_warning(&status)
    } else {
        memory::low_memory_warning(&status, memory::LOW_MEMORY_BYTES)
    };
    MemoryCheck { status, warning }
}

#[derive(Serialize)]
struct Permissions {
    microphone: Permission,
    system_audio: Permission,
}

#[tauri::command]
fn permissions() -> Permissions {
    Permissions {
        microphone: habibi_audio::mic_permission(),
        system_audio: habibi_audio::system_audio_permission(),
    }
}

#[derive(Serialize)]
struct Started {
    meeting_id: String,
    notices: Vec<Notice>,
    mic: bool,
    system_audio: bool,
}

#[tauri::command]
async fn start_recording(app: AppHandle, state: State<'_, AppState>) -> Result<Started, String> {
    if state.recording.lock().unwrap().is_some() {
        return Err("Already recording.".into());
    }
    let (asr, vad) = (catalogue::parakeet_en(), catalogue::silero_vad());
    if !state.models.is_installed(&asr) || !state.models.is_installed(&vad) {
        return Err("The English speech model isn't downloaded yet.".into());
    }
    if state.starting.swap(true, Ordering::SeqCst) {
        return Err("A recording is already starting.".into());
    }
    let _starting = StartingGuard(&state.starting);
    state.generation.fetch_add(1, Ordering::SeqCst);
    let mut notices = vec![];

    // Ask for the microphone first, so the prompt appears before anything else.
    let mic = tauri::async_runtime::spawn_blocking(habibi_audio::request_mic_permission)
        .await
        .map_err(|e| e.to_string())?;
    log::info!("microphone permission: {mic:?}");

    // Load the model (once; reused across recordings until it is unloaded).
    if state.slot.loaded().is_none()
        && let Some(w) = memory::low_memory_warning(&memory::current(), memory::LOW_MEMORY_BYTES)
    {
        notices.push(Notice {
            level: "warning",
            message: w,
            settings_url: None,
        });
    }
    let asr_dir = state.models.model_dir(&asr);
    let engine: Arc<dyn SpeechEngine> = {
        let app2 = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let st = app2.state::<AppState>();
            st.slot.get_or_load(catalogue::PARAKEET_EN_ID, || {
                Ok(Arc::new(ParakeetEngine::load(
                    catalogue::PARAKEET_EN_ID,
                    &asr_dir,
                    ASR_THREADS,
                )?))
            })
        })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?
    };

    let events = app.clone();
    let session = Session::start(
        &state.meetings,
        engine,
        &state.models.model_dir(&vad),
        PipelineConfig::default(),
        move |ev| match ev {
            PipelineEvent::Segment(seg) => {
                let _ = events.emit("transcript", seg);
            }
            PipelineEvent::Error { message } => notify(&events, "error", message, None),
        },
    )?;

    let sink = session.sink();
    let capture = match Capture::start(Arc::new(move |stream, samples| sink.send(stream, samples)))
    {
        Ok(c) => c,
        Err(e) => {
            // Nothing could be captured: remove the empty meeting.
            let dir = session.dir().to_path_buf();
            let _ = session.stop();
            let _ = std::fs::remove_dir_all(dir);
            schedule_unload(&app);
            return Err(e.to_string());
        }
    };
    notices.extend(capture.notices.iter().cloned().map(Notice::from));
    let monitor_stop = Arc::new(AtomicBool::new(false));
    spawn_monitor(
        app.clone(),
        capture.stats.clone(),
        capture.system_running(),
        monitor_stop.clone(),
    );

    let started = Started {
        meeting_id: session.id().to_string(),
        notices,
        mic: capture.mic_running(),
        system_audio: capture.system_running(),
    };
    *state.recording.lock().unwrap() = Some(Active {
        session,
        capture,
        monitor_stop,
    });
    Ok(started)
}

/// Watches memory and the system-audio stream while recording.
fn spawn_monitor(
    app: AppHandle,
    stats: Arc<habibi_audio::CaptureStats>,
    system: bool,
    stop: Arc<AtomicBool>,
) {
    std::thread::spawn(move || {
        let mut ticks = 0u32;
        let mut warned_memory = false;
        let mut warned_silent = false;
        while !stop.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(500));
            ticks += 1;
            if ticks.is_multiple_of(10) {
                // Every 5 s.
                match memory::recording_warning(&memory::current()) {
                    Some(w) if !warned_memory => {
                        warned_memory = true;
                        notify(&app, "warning", w, None);
                    }
                    None => warned_memory = false,
                    _ => {}
                }
            }
            // A denied tap delivers perfect silence rather than an error. After 10 s
            // of nothing but zeros, say so (it may also just be a quiet Mac).
            if system && !warned_silent && ticks == 20 {
                let samples = stats.system_samples.load(Ordering::Relaxed);
                if samples > 0 && !stats.system_signal_seen.load(Ordering::Relaxed) {
                    warned_silent = true;
                    notify(
                        &app,
                        "info",
                        "No sound from other apps yet. If a call is playing and nothing appears under \"Others\", Habibi may not be allowed to record system audio: check Privacy & Security → Screen & System Audio Recording.",
                        Some(SYSTEM_AUDIO_SETTINGS_URL.to_string()),
                    );
                }
            }
        }
    });
}

#[tauri::command]
async fn stop_recording(app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    let active = state
        .recording
        .lock()
        .unwrap()
        .take()
        .ok_or("Not recording.")?;
    active.monitor_stop.store(true, Ordering::SeqCst);
    let id = active.session.id().to_string();
    // Stop capture first (it holds audio senders), then wait for the last text.
    let result = tauri::async_runtime::spawn_blocking(move || {
        active.capture.stop();
        active.session.stop()
    })
    .await
    .map_err(|e| e.to_string())?;
    schedule_unload(&app);
    result.map_err(|e| format!("The meeting could not be saved completely: {e}"))?;
    Ok(id)
}

/// Free the speech model a while after recording, unless a new recording starts.
fn schedule_unload(app: &AppHandle) {
    let app = app.clone();
    let generation = app.state::<AppState>().generation.load(Ordering::SeqCst);
    std::thread::spawn(move || {
        std::thread::sleep(UNLOAD_AFTER);
        let st = app.state::<AppState>();
        if st.generation.load(Ordering::SeqCst) == generation
            && st.recording.lock().unwrap().is_none()
        {
            st.slot.unload();
            log::info!("speech model unloaded");
        }
    });
}

#[tauri::command]
fn is_recording(state: State<'_, AppState>) -> bool {
    state.recording.lock().unwrap().is_some()
}

#[tauri::command]
fn list_meetings(state: State<'_, AppState>) -> Vec<MeetingSummary> {
    state.meetings.list()
}

#[tauri::command]
fn get_meeting(state: State<'_, AppState>, id: String) -> Result<MeetingDetail, String> {
    state
        .meetings
        .read(&id)
        .ok_or_else(|| "That meeting could not be found.".into())
}

/// Open the meetings folder, or one meeting's folder, in Finder.
#[tauri::command]
fn open_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    id: Option<String>,
) -> Result<(), String> {
    let root = state.meetings.root();
    let path = match id {
        Some(id) => {
            let d = state
                .meetings
                .read(&id)
                .ok_or("That meeting could not be found.")?;
            d.summary.path
        }
        None => {
            std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
            root.to_path_buf()
        }
    };
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| e.to_string())
}

/// Open a System Settings privacy pane. Only those URLs are accepted.
#[tauri::command]
fn open_settings(app: AppHandle, url: String) -> Result<(), String> {
    if !url.starts_with("x-apple.systempreferences:com.apple.preference.security?Privacy_") {
        return Err("Not a privacy settings link.".into());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data = app.path().app_data_dir()?;
            let docs = app
                .path()
                .document_dir()
                .unwrap_or_else(|_| app.path().home_dir().unwrap_or_default());
            app.manage(AppState {
                meetings: MeetingStore::new(docs.join("Habibi")),
                models: Arc::new(ModelManager::new(data.join("models"))),
                slot: ModelSlot::new(),
                recording: Mutex::new(None),
                download: Mutex::new(None),
                generation: AtomicU64::new(0),
                starting: AtomicBool::new(false),
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            // Leaving the app while idle: free the speech model straight away.
            if let WindowEvent::Focused(false) = event {
                let st = window.state::<AppState>();
                // Never while a recording starts: the model may be loading under the slot's lock.
                if !st.starting.load(Ordering::SeqCst)
                    && st.recording.lock().unwrap().is_none()
                    && st.slot.loaded().is_some()
                {
                    st.slot.unload();
                    log::info!("speech model unloaded (app in background)");
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            model_status,
            download_models,
            cancel_download,
            memory_check,
            permissions,
            start_recording,
            stop_recording,
            is_recording,
            list_meetings,
            get_meeting,
            open_folder,
            open_settings,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Habibi");
}
