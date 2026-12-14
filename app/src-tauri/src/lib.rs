//! Habibi's Tauri layer: commands and events over `habibi-core` and `habibi-audio`.
//!
//! Network use: the model download, through `ModelManager` and its fixed
//! list of hosts; and cloud notes, only when the user has set up their own
//! key and approved exactly what is sent (checked in `habibi_core::notes::cloud`).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use habibi_audio::{Capture, CaptureNotice, Permission, SYSTEM_AUDIO_SETTINGS_URL};
use habibi_core::engine::{ModelSlot, SpeechEngine, load_detector, load_language};
use habibi_core::languages::{self, Language};
use habibi_core::meeting::{MeetingDetail, MeetingStore, MeetingSummary};
use habibi_core::memory;
use habibi_core::models::{CancelFlag, Conversion, DiskSpace, ModelManager, catalogue};
use habibi_core::notes::NotesLanguage;
use habibi_core::notes::backend::{LocalWorker, NotesBackend, worker_path};
use habibi_core::notes::cloud::{self, CloudBackend, CloudConfig, Consent, Preview};
use habibi_core::notes::runner::{self, NotesJob, NotesTask, RunError, Stage};
use habibi_core::pipeline::{PipelineConfig, PipelineEvent, Resolver, Routing};
use habibi_core::secrets::{self, Keychain, SecretStore};
use habibi_core::session::Session;
use habibi_core::settings::{NotesSettings, Settings};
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
    slot: Arc<ModelSlot>,
    settings: Mutex<Settings>,
    settings_path: PathBuf,
    recording: Mutex<Option<Active>>,
    download: Mutex<Option<CancelFlag>>,
    /// Bumped on every recording start, so a pending unload can tell it is stale.
    generation: AtomicU64,
    /// True while a recording is starting (the model may be loading).
    starting: AtomicBool,
    /// The notes being written, if any.
    notes: Mutex<Option<NotesRun>>,
    notes_generation: AtomicU64,
    /// Where the cloud-notes key is kept: the macOS Keychain.
    secrets: Arc<dyn SecretStore>,
}

struct NotesRun {
    id: u64,
    meeting_id: String,
    task: NotesTask,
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

fn installed(state: &AppState, model_id: &str) -> bool {
    catalogue::get(model_id).is_some_and(|m| state.models.is_installed(&m))
}

/// One credit per model family, with the conversion's own licence beside the original's.
#[derive(Serialize)]
struct Credit {
    name: String,
    licence: String,
    credit: String,
    source_url: String,
    conversion: Option<Conversion>,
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
    let mut credits: Vec<Credit> = vec![];
    for m in catalogue::all() {
        if credits
            .iter()
            .any(|c| c.name == m.family && c.credit == m.credit)
        {
            continue;
        }
        credits.push(Credit {
            name: m.family,
            licence: m.licence,
            credit: m.credit,
            source_url: m.source_url,
            conversion: m.conversion,
        });
    }
    credits.push(Credit {
        name: "llama.cpp".into(),
        licence: "MIT".into(),
        credit: "llama.cpp by Georgi Gerganov and the ggml authors, MIT licence. Runs the notes models on this Mac.".into(),
        source_url: "https://github.com/ggml-org/llama.cpp".into(),
        conversion: None,
    });
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        meetings_dir: state.meetings.root().to_path_buf(),
        models_dir: state.models.root().to_path_buf(),
        credits,
    }
}

/// A pack component as the model manager shows it: what it costs to download,
/// under what licence, and whose work it is, before anything is fetched.
#[derive(Serialize)]
struct ComponentView {
    model_id: String,
    label: String,
    size_bytes: u64,
    remaining_bytes: u64,
    installed: bool,
    licence: String,
    credit: String,
    conversion: Option<Conversion>,
}

#[derive(Serialize)]
struct PackView {
    id: String,
    name: String,
    description: String,
    pick_components: bool,
    components: Vec<ComponentView>,
}

#[derive(Serialize)]
struct PacksView {
    packs: Vec<PackView>,
    /// Silero VAD: needed by every language, downloaded with the first pack.
    vad_installed: bool,
    vad_bytes: u64,
    downloading: bool,
    /// Free space where models are kept.
    free_bytes: Option<u64>,
    disk_margin_bytes: u64,
}

#[tauri::command]
fn packs(state: State<'_, AppState>) -> PacksView {
    let mm = &state.models;
    let vad = catalogue::silero_vad();
    PacksView {
        packs: languages::packs()
            .into_iter()
            .map(|p| PackView {
                id: p.id,
                name: p.name,
                description: p.description,
                pick_components: p.pick_components,
                components: p
                    .components
                    .into_iter()
                    .filter_map(|c| {
                        let spec = catalogue::get(&c.model_id)?;
                        Some(ComponentView {
                            installed: mm.is_installed(&spec),
                            remaining_bytes: mm.remaining_bytes(&spec),
                            size_bytes: spec.total_size(),
                            model_id: c.model_id,
                            label: c.label,
                            licence: spec.licence,
                            credit: spec.credit,
                            conversion: spec.conversion,
                        })
                    })
                    .collect(),
            })
            .collect(),
        vad_installed: mm.is_installed(&vad),
        vad_bytes: vad.total_size(),
        downloading: state.download.lock().unwrap().is_some(),
        free_bytes: habibi_core::models::RealDisk.available(mm.root()).ok(),
        disk_margin_bytes: habibi_core::models::DISK_MARGIN,
    }
}

#[derive(Clone, Serialize)]
struct DownloadProgress {
    bytes_done: u64,
    bytes_total: u64,
}

/// Download the chosen models (resuming any earlier attempt), plus Silero VAD if
/// it is missing. Free disk is checked for all of it before any request.
#[tauri::command]
async fn download(
    app: AppHandle,
    state: State<'_, AppState>,
    model_ids: Vec<String>,
) -> Result<(), String> {
    let notes_only = !model_ids.is_empty()
        && model_ids
            .iter()
            .all(|id| catalogue::notes_models().iter().any(|m| &m.id == id));
    // Voice activity detection is for transcription, not needed for notes alone.
    let mut specs = if notes_only {
        vec![]
    } else {
        vec![catalogue::silero_vad()]
    };
    for id in &model_ids {
        specs.push(catalogue::get(id).ok_or_else(|| format!("Unknown model {id}."))?);
    }
    let cancel = {
        let mut d = state.download.lock().unwrap();
        if d.is_some() {
            return Err("A download is already running.".into());
        }
        let c = CancelFlag::default();
        *d = Some(c.clone());
        c
    };
    let result = state
        .models
        .ensure_all(&specs, &cancel, |p| {
            let _ = app.emit(
                "model-progress",
                DownloadProgress {
                    bytes_done: p.bytes_done,
                    bytes_total: p.bytes_total,
                },
            );
        })
        .await
        .map_err(|e| e.to_string());
    *state.download.lock().unwrap() = None;
    result
}

/// Delete a downloaded model. Refused while recording or while it is loaded.
#[tauri::command]
fn remove_model(state: State<'_, AppState>, model_id: String) -> Result<(), String> {
    if state.recording.lock().unwrap().is_some() || state.starting.load(Ordering::SeqCst) {
        return Err("Stop the recording before removing a model.".into());
    }
    if state.download.lock().unwrap().is_some() {
        return Err("Wait for the download to finish before removing a model.".into());
    }
    if state.notes.lock().unwrap().is_some() {
        return Err("Wait for the notes to finish before removing a model.".into());
    }
    let spec = catalogue::get(&model_id).ok_or("Unknown model.")?;
    if model_id == catalogue::SILERO_VAD_ID {
        return Err("Voice activity detection is needed by every language.".into());
    }
    // Free it first if it is the loaded one.
    if state
        .slot
        .loaded()
        .is_some_and(|k| k == model_id || k.starts_with(&format!("{model_id}@")))
    {
        state.slot.unload();
    }
    state.models.remove(&spec).map_err(|e| e.to_string())
}

/// A meeting language, with whether its model is downloaded.
#[derive(Serialize)]
struct LanguageView {
    #[serde(flatten)]
    language: Language,
    installed: bool,
}

#[derive(Serialize)]
struct LanguagesView {
    languages: Vec<LanguageView>,
    /// Automatic detection is offered when Whisper base is downloaded and at
    /// least two of English, Arabic and Hindi are.
    detect_available: bool,
    detectable: Vec<&'static str>,
    selected: String,
    output_script: String,
    vad_installed: bool,
}

fn languages_view(state: &AppState) -> LanguagesView {
    let is_installed = |id: &str| installed(state, id);
    let detectable = languages::detectable_installed(is_installed);
    let settings = state.settings.lock().unwrap().clone();
    LanguagesView {
        languages: languages::all()
            .into_iter()
            .map(|l| LanguageView {
                installed: installed(state, &l.model_id),
                language: l,
            })
            .collect(),
        detect_available: installed(state, catalogue::WHISPER_BASE_ID) && detectable.len() >= 2,
        detectable,
        selected: settings.language,
        output_script: settings.output_script,
        vad_installed: installed(state, catalogue::SILERO_VAD_ID),
    }
}

#[tauri::command]
fn get_languages(state: State<'_, AppState>) -> LanguagesView {
    languages_view(&state)
}

/// Remember the meeting language chosen in the picker.
#[tauri::command]
fn set_language(state: State<'_, AppState>, language: String) -> Result<(), String> {
    if language != languages::AUTO && languages::get(&language).is_none() {
        return Err(format!("Unknown language {language}."));
    }
    let mut s = state.settings.lock().unwrap();
    s.set_language(&language);
    s.save(&state.settings_path).map_err(|e| e.to_string())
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

#[derive(Clone, Serialize)]
struct LanguageChanged {
    id: String,
    detected: bool,
}

#[derive(Serialize)]
struct Started {
    meeting_id: String,
    notices: Vec<Notice>,
    mic: bool,
    system_audio: bool,
}

/// Loads the model for a language change during a meeting, through the slot.
fn resolver(app: &AppHandle) -> Resolver {
    let app = app.clone();
    Arc::new(move |target| {
        let st = app.state::<AppState>();
        let last_arabic = st.settings.lock().unwrap().last_arabic.clone();
        let lang =
            languages::resolve_target(&target, |id| installed(&st, id), last_arabic.as_deref())
                .ok_or_else(|| {
                    habibi_core::engine::EngineError::NotDownloaded(match &target {
                        habibi_core::pipeline::Target::Detected(code) => {
                            format!("A model for the detected language ({code})")
                        }
                        habibi_core::pipeline::Target::Chosen(id) => id.clone(),
                    })
                })?;
        let engine = load_language(&st.slot, &st.models, &lang, ASR_THREADS)?;
        Ok((lang.id, engine))
    })
}

#[tauri::command]
async fn start_recording(
    app: AppHandle,
    state: State<'_, AppState>,
    language: String,
) -> Result<Started, String> {
    if state.recording.lock().unwrap().is_some() {
        return Err("Already recording.".into());
    }
    if !installed(&state, catalogue::SILERO_VAD_ID) {
        return Err("Download a language pack first.".into());
    }
    let auto = language == languages::AUTO;
    let chosen = if auto {
        if !languages_view(&state).detect_available {
            return Err("Automatic detection needs its 60 MB model and at least two of English, Arabic and Hindi. Download them in Settings → Language packs.".into());
        }
        None
    } else {
        let l = languages::get(&language).ok_or_else(|| format!("Unknown language {language}."))?;
        if !installed(&state, &l.model_id) {
            return Err(format!(
                "{} isn't downloaded yet. Download it in Settings → Language packs.",
                l.name
            ));
        }
        Some(l)
    };
    if state.starting.swap(true, Ordering::SeqCst) {
        return Err("A recording is already starting.".into());
    }
    let _starting = StartingGuard(&state.starting);
    state.generation.fetch_add(1, Ordering::SeqCst);
    let mut notices = vec![];

    // Notes still being written: stop them, and wait until their model is
    // gone, before the speech model loads.
    let running_notes = state.notes.lock().unwrap().take();
    if let Some(run) = running_notes {
        // Its thread reports the cancellation (`notes-done`) as it ends.
        tauri::async_runtime::spawn_blocking(move || run.task.cancel_and_wait())
            .await
            .map_err(|e| e.to_string())?;
        notices.push(Notice {
            level: "info",
            message: "Notes for the last meeting were stopped so this recording could start. You can write them again from that meeting.".into(),
            settings_url: None,
        });
    }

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
    // Loads through the slot: whatever else was loaded is freed first.
    let engine: Arc<dyn SpeechEngine> = {
        let app2 = app.clone();
        let chosen = chosen.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let st = app2.state::<AppState>();
            match &chosen {
                Some(l) => load_language(&st.slot, &st.models, l, ASR_THREADS),
                None => load_detector(&st.slot, &st.models, ASR_THREADS as usize),
            }
        })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?
    };
    let config = match &chosen {
        Some(l) => l.pipeline_config(),
        None => PipelineConfig::for_detection(),
    };
    let detectable = languages_view(&state).detectable;
    let routing = Routing {
        resolver: resolver(&app),
        detect_candidates: detectable.iter().map(|s| s.to_string()).collect(),
        detect_after_s: languages::DETECT_AFTER_S,
    };

    let events = app.clone();
    let session = Session::start(
        &state.meetings,
        engine,
        &language,
        Some(routing),
        &state.models.model_dir(&catalogue::silero_vad()),
        config,
        move |ev| match ev {
            PipelineEvent::Segment(seg) => {
                let _ = events.emit("transcript", seg);
            }
            PipelineEvent::Error { message } => notify(&events, "error", message, None),
            PipelineEvent::Language { id, detected } => {
                let _ = events.emit("language", LanguageChanged { id, detected });
            }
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
    result.map_err(|e| {
        schedule_unload(&app);
        format!("The meeting could not be saved completely: {e}")
    })?;
    // Notes on this Mac, if chosen: the speech model is freed right away for
    // them (one model at a time). Cloud notes are never automatic: each send
    // is approved first.
    let settings = state.settings.lock().unwrap().notes.clone();
    let has_lines = state
        .meetings
        .read(&id)
        .is_some_and(|m| !m.lines.is_empty());
    if settings.auto_after_recording && has_lines && installed(&state, &settings.local_model) {
        if let Err(e) = start_notes(
            &app,
            &id,
            Engine::Local(settings.local_model),
            settings.language,
        ) {
            notify(&app, "warning", e, None);
            schedule_unload(&app);
        }
    } else {
        schedule_unload(&app);
    }
    Ok(id)
}

// ---------------------------------------------------------------------------
// Meeting notes

#[derive(Serialize)]
struct NotesModelView {
    id: String,
    name: String,
    installed: bool,
}

#[derive(Serialize)]
struct NotesSettingsView {
    settings: NotesSettings,
    /// Whether a key is saved for the configured cloud service. The key itself never leaves the Keychain.
    has_key: bool,
    models: Vec<NotesModelView>,
    anthropic_default: CloudConfig,
    openai_default_base: &'static str,
    /// The notes being written now, if any.
    running: Option<String>,
}

fn notes_view(state: &AppState) -> NotesSettingsView {
    let settings = state.settings.lock().unwrap().notes.clone();
    NotesSettingsView {
        has_key: settings
            .cloud
            .as_ref()
            .is_some_and(|c| secrets::has_cloud_key(state.secrets.as_ref(), c)),
        models: catalogue::notes_models()
            .into_iter()
            .map(|m| NotesModelView {
                installed: state.models.is_installed(&m),
                id: m.id,
                name: m.family,
            })
            .collect(),
        anthropic_default: CloudConfig::anthropic(),
        openai_default_base: cloud::OPENAI_BASE,
        running: state
            .notes
            .lock()
            .unwrap()
            .as_ref()
            .map(|r| r.meeting_id.clone()),
        settings,
    }
}

#[tauri::command]
fn notes_settings(state: State<'_, AppState>) -> NotesSettingsView {
    notes_view(&state)
}

#[tauri::command]
fn set_notes_settings(
    state: State<'_, AppState>,
    settings: NotesSettings,
) -> Result<NotesSettingsView, String> {
    if catalogue::notes_models()
        .iter()
        .all(|m| m.id != settings.local_model)
    {
        return Err("Unknown notes model.".into());
    }
    if let Some(c) = &settings.cloud {
        c.validate()?;
    }
    {
        let mut s = state.settings.lock().unwrap();
        s.notes = settings;
        s.save(&state.settings_path).map_err(|e| e.to_string())?;
    }
    Ok(notes_view(&state))
}

/// Save the API key for the configured cloud service, in the Keychain.
#[tauri::command]
fn set_cloud_key(state: State<'_, AppState>, key: String) -> Result<NotesSettingsView, String> {
    let cloud = state
        .settings
        .lock()
        .unwrap()
        .notes
        .cloud
        .clone()
        .ok_or("Choose a cloud service first.")?;
    secrets::save_cloud_key(state.secrets.as_ref(), &cloud, &key)?;
    Ok(notes_view(&state))
}

#[tauri::command]
fn remove_cloud_key(state: State<'_, AppState>) -> Result<NotesSettingsView, String> {
    let cloud = state.settings.lock().unwrap().notes.cloud.clone();
    if let Some(c) = cloud {
        state.secrets.delete(&c.service_id())?;
    }
    Ok(notes_view(&state))
}

fn notes_job(
    state: &AppState,
    meeting_id: &str,
    language: NotesLanguage,
) -> Result<NotesJob, String> {
    let m = state
        .meetings
        .read(meeting_id)
        .ok_or("That meeting could not be found.")?;
    if m.lines.is_empty() {
        return Err(
            "This meeting has no transcript, so there is nothing to write notes from.".into(),
        );
    }
    Ok(NotesJob {
        lines: m.lines,
        meeting_language: m.summary.language,
        language,
    })
}

/// Exactly what cloud notes would send, and where, for the user to approve.
#[tauri::command]
fn notes_preview(
    state: State<'_, AppState>,
    meeting_id: String,
    language: NotesLanguage,
) -> Result<Preview, String> {
    let cloud =
        state.settings.lock().unwrap().notes.cloud.clone().ok_or(
            "Cloud notes aren't set up. Add a service and key in Settings → Meeting notes.",
        )?;
    cloud.validate()?;
    if !secrets::has_cloud_key(state.secrets.as_ref(), &cloud) {
        return Err(
            "No API key is saved for this service. Add one in Settings → Meeting notes.".into(),
        );
    }
    let job = notes_job(&state, &meeting_id, language)?;
    Ok(cloud::preview(&cloud, &job.cloud_request()))
}

enum Engine {
    Local(String),
    Cloud(Consent),
}

#[derive(Clone, Serialize)]
struct NotesProgress {
    meeting_id: String,
    #[serde(flatten)]
    stage: Stage,
}

#[derive(Clone, Serialize)]
struct NotesDone {
    meeting_id: String,
    error: Option<String>,
    cancelled: bool,
}

/// Start writing notes for a meeting on a background thread. Progress and
/// the result arrive as `notes-progress` and `notes-done` events.
fn start_notes(
    app: &AppHandle,
    meeting_id: &str,
    engine: Engine,
    language: NotesLanguage,
) -> Result<(), String> {
    let state = app.state::<AppState>();
    if state.recording.lock().unwrap().is_some() || state.starting.load(Ordering::SeqCst) {
        return Err("Notes are written after a recording stops.".into());
    }
    let mut current = state.notes.lock().unwrap();
    if current.is_some() {
        return Err("Notes are already being written.".into());
    }
    let job = notes_job(&state, meeting_id, language)?;
    let cloud_config = state.settings.lock().unwrap().notes.cloud.clone();
    if let Engine::Local(model_id) = &engine
        && !installed(&state, model_id)
    {
        return Err("The notes model isn't downloaded yet. Download it in Settings → Language packs → Meeting notes.".into());
    }
    let id = state.notes_generation.fetch_add(1, Ordering::SeqCst) + 1;
    let (app2, mid) = (app.clone(), meeting_id.to_string());
    let task = NotesTask::spawn(move |control| {
        let st = app2.state::<AppState>();
        let progress = |stage: Stage| {
            let _ = app2.emit(
                "notes-progress",
                NotesProgress {
                    meeting_id: mid.clone(),
                    stage,
                },
            );
        };
        let models = st.models.clone();
        let result = match engine {
            Engine::Local(model_id) => {
                let spec = catalogue::get(&model_id).expect("checked above");
                let smaller = (model_id == catalogue::QWEN_4B_ID
                    && installed(&st, catalogue::QWEN_2B_ID))
                .then_some("Qwen3.5-2B");
                runner::run(
                    &job,
                    &st.slot,
                    || {
                        memory::notes_check(&memory::current(), &model_id, smaller)
                            .map(|w| w.into_iter().collect())
                    },
                    || {
                        let gguf = models.model_dir(&spec).join(&spec.files[0].name);
                        let w = LocalWorker::start(&worker_path(), &gguf, &spec.family)?;
                        Ok(Box::new(w) as Box<dyn NotesBackend>)
                    },
                    &control,
                    &progress,
                )
            }
            Engine::Cloud(consent) => runner::run(
                &job,
                &st.slot,
                || Ok(vec![]),
                || {
                    let c = cloud_config.ok_or("Cloud notes aren't set up.")?;
                    let key = st.secrets.get(&c.service_id())?.unwrap_or_default();
                    Ok(Box::new(CloudBackend::new(c, key, consent)?) as Box<dyn NotesBackend>)
                },
                &control,
                &progress,
            ),
        };
        let done = match result {
            Ok((notes, warnings)) => {
                for w in warnings {
                    notify(&app2, "warning", w, None);
                }
                match st.meetings.save_notes(&mid, &notes) {
                    Ok(()) => NotesDone {
                        meeting_id: mid.clone(),
                        error: None,
                        cancelled: false,
                    },
                    Err(e) => NotesDone {
                        meeting_id: mid.clone(),
                        error: Some(format!("The notes could not be saved: {e}")),
                        cancelled: false,
                    },
                }
            }
            Err(RunError::Cancelled) => NotesDone {
                meeting_id: mid.clone(),
                error: None,
                cancelled: true,
            },
            Err(RunError::Failed(m)) => NotesDone {
                meeting_id: mid.clone(),
                error: Some(m),
                cancelled: false,
            },
        };
        {
            let mut cur = st.notes.lock().unwrap();
            if cur.as_ref().is_some_and(|r| r.id == id) {
                *cur = None;
            }
        }
        let _ = app2.emit("notes-done", done);
    });
    *current = Some(NotesRun {
        id,
        meeting_id: meeting_id.to_string(),
        task,
    });
    Ok(())
}

/// Write (or rewrite) a meeting's notes. `engine` is "local" or "cloud". For
/// the cloud, `consent_token` is the token of the preview the user approved;
/// `dont_ask_again` trusts this service from now on.
#[tauri::command]
fn generate_notes(
    app: AppHandle,
    state: State<'_, AppState>,
    meeting_id: String,
    engine: String,
    language: NotesLanguage,
    consent_token: Option<String>,
    dont_ask_again: bool,
) -> Result<(), String> {
    let engine = match engine.as_str() {
        "local" => Engine::Local(state.settings.lock().unwrap().notes.local_model.clone()),
        "cloud" => {
            let mut s = state.settings.lock().unwrap();
            let cloud = s.notes.cloud.clone().ok_or(
                "Cloud notes aren't set up. Add a service and key in Settings → Meeting notes.",
            )?;
            if dont_ask_again {
                // Only from an approved preview of this exact request.
                let job = notes_job(&state, &meeting_id, language)?;
                let expected = cloud::preview(&cloud, &job.cloud_request()).token;
                if consent_token.as_deref() != Some(expected.as_str()) {
                    return Err(
                        "Review what will be sent before choosing not to be asked again.".into(),
                    );
                }
                if !s.notes.cloud_trusted.contains(&cloud.service_id()) {
                    s.notes.cloud_trusted.push(cloud.service_id());
                    s.save(&state.settings_path).map_err(|e| e.to_string())?;
                }
            }
            Engine::Cloud(Consent::for_service(
                &cloud,
                &s.notes.cloud_trusted,
                consent_token,
            ))
        }
        _ => return Err("Unknown notes engine.".into()),
    };
    start_notes(&app, &meeting_id, engine, language)
}

#[tauri::command]
async fn cancel_notes(state: State<'_, AppState>) -> Result<(), String> {
    let run = state.notes.lock().unwrap().take();
    if let Some(run) = run {
        tauri::async_runtime::spawn_blocking(move || run.task.cancel_and_wait())
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(())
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

/// Switch a running meeting to another language. The model loads in the
/// background (the old one is freed first); a `language` event confirms it.
#[tauri::command]
fn change_language(state: State<'_, AppState>, language: String) -> Result<(), String> {
    let l = languages::get(&language).ok_or_else(|| format!("Unknown language {language}."))?;
    if !installed(&state, &l.model_id) {
        return Err(format!("{} isn't downloaded yet.", l.name));
    }
    let rec = state.recording.lock().unwrap();
    let active = rec.as_ref().ok_or("Not recording.")?;
    active.session.set_language(&language);
    Ok(())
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
            let settings_path = data.join("settings.json");
            app.manage(AppState {
                meetings: MeetingStore::new(docs.join("Habibi")),
                models: Arc::new(ModelManager::new(data.join("models"))),
                slot: Arc::new(ModelSlot::new()),
                settings: Mutex::new(Settings::load(&settings_path)),
                settings_path,
                recording: Mutex::new(None),
                download: Mutex::new(None),
                generation: AtomicU64::new(0),
                starting: AtomicBool::new(false),
                notes: Mutex::new(None),
                notes_generation: AtomicU64::new(0),
                secrets: Arc::new(Keychain::app()),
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
            packs,
            download,
            remove_model,
            get_languages,
            set_language,
            change_language,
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
            notes_settings,
            set_notes_settings,
            set_cloud_key,
            remove_cloud_key,
            notes_preview,
            generate_notes,
            cancel_notes,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Habibi");
}
