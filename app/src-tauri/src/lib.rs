//! Habibi's Tauri layer: commands and events over `habibi-core` and `habibi-audio`.
//!
//! Network use: the model download, through `ModelManager` and its fixed
//! list of hosts; and cloud notes, only when the user has set up their own
//! key and approved exactly what is sent (checked in `habibi_core::notes::cloud`).

mod clipboard;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use habibi_audio::file::{self as audio_file, FileInfo, RealCodec};
use habibi_audio::{Capture, CaptureNotice, Permission, SYSTEM_AUDIO_SETTINGS_URL};
use habibi_core::consent::{self, ConsentSettings};
use habibi_core::engine::{ModelSlot, SpeechEngine, load_detector, load_language};
use habibi_core::import::{self, Feed, ImportError, ImportProgress, ImportRequest};
use habibi_core::languages::{self, Language};
use habibi_core::meeting::{
    IMPORT_SPEAKER, MeetingDetail, MeetingStore, MeetingSummary, append_line_as,
};
use habibi_core::memory;
use habibi_core::models::{CancelFlag, Conversion, DiskSpace, ModelManager, catalogue};
use habibi_core::notes::NotesLanguage;
use habibi_core::notes::backend::{LocalWorker, NotesBackend, worker_path};
use habibi_core::notes::cloud::{self, CloudBackend, CloudConfig, Consent, Preview};
use habibi_core::notes::runner::{self, NotesJob, NotesTask, RunError, Stage};
use habibi_core::pipeline::{PipelineConfig, PipelineEvent, Resolver, Routing, Transcriber};
use habibi_core::secrets::{self, Keychain, SecretStore};
use habibi_core::session::Session;
use habibi_core::settings::{NotesSettings, Settings};
use habibi_core::storage::{self, AudioStorage};
use serde::Serialize;
use tauri::menu::{Menu, MenuItem, MenuItemKind};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

/// Unload the speech model this long after a recording ends.
const UNLOAD_AFTER: Duration = Duration::from_secs(60);
/// Speech threads: half the M1's performance cores, so the UI stays smooth.
const ASR_THREADS: i32 = 2;

struct Active {
    session: Session,
    capture: Capture,
    monitor_stop: Arc<AtomicBool>,
    /// The user copied a message saying nothing is uploaded during this meeting.
    told_no_upload: bool,
}

/// A file being imported.
struct ImportRun {
    cancel: Arc<AtomicBool>,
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
    /// The file being imported, if any.
    import: Mutex<Option<ImportRun>>,
}

impl AppState {
    fn importing(&self) -> bool {
        self.import.lock().unwrap().is_some()
    }

    /// Cloud notes are set up: a service and its key. Then the default
    /// "Let people know" message must not promise that nothing is uploaded.
    fn cloud_ready(&self) -> bool {
        let cloud = self.settings.lock().unwrap().notes.cloud.clone();
        cloud.is_some_and(|c| secrets::has_cloud_key(self.secrets.as_ref(), &c))
    }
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
    credits.push(Credit {
        name: "Opus (libopus)".into(),
        licence: "BSD-3-Clause".into(),
        credit: "Copyright 2001-2023 Xiph.Org, Skype Limited, Octasic, Jean-Marc Valin, Timothy B. Terriberry, CSIRO, Gregory Maxwell, Mark Borgerding, Erik de Castro Lopo, Mozilla, Amazon. BSD 3-clause licence. Decodes imported WhatsApp voice notes.".into(),
        source_url: "https://opus-codec.org".into(),
        conversion: None,
    });
    credits.push(Credit {
        name: "ogg (Rust crate)".into(),
        licence: "BSD-3-Clause".into(),
        credit: "Copyright (c) 2016-2017 est31 and contributors; Copyright (c) 2002-2015 Xiph.org Foundation. BSD 3-clause licence. Reads the Ogg container of voice notes.".into(),
        source_url: "https://github.com/RustAudio/ogg".into(),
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
    if state.importing() {
        return Err("Wait for the import to finish before removing a model.".into());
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

/// The language picked for a recording or an import: None for "Detect
/// automatically". Refused if its model isn't downloaded.
fn chosen_language(state: &AppState, language: &str) -> Result<Option<Language>, String> {
    if !installed(state, catalogue::SILERO_VAD_ID) {
        return Err("Download a language pack first.".into());
    }
    if language == languages::AUTO {
        if !languages_view(state).detect_available {
            return Err("Automatic detection needs its 60 MB model and at least two of English, Arabic and Hindi. Download them in Settings → Language packs.".into());
        }
        return Ok(None);
    }
    let l = languages::get(language).ok_or_else(|| format!("Unknown language {language}."))?;
    if !installed(state, &l.model_id) {
        return Err(format!(
            "{} isn't downloaded yet. Download it in Settings → Language packs.",
            l.name
        ));
    }
    Ok(Some(l))
}

/// Notes still being written: stop them and wait until their model is gone,
/// before a speech model loads. Returns the notice to show.
async fn stop_running_notes(state: &AppState, for_what: &str) -> Result<Option<Notice>, String> {
    let running_notes = state.notes.lock().unwrap().take();
    let Some(run) = running_notes else {
        return Ok(None);
    };
    // Its thread reports the cancellation (`notes-done`) as it ends.
    tauri::async_runtime::spawn_blocking(move || run.task.cancel_and_wait())
        .await
        .map_err(|e| e.to_string())?;
    Ok(Some(Notice {
        level: "info",
        message: format!(
            "Notes for the last meeting were stopped so {for_what} could start. You can write them again from that meeting."
        ),
        settings_url: None,
    }))
}

/// Load the speech model for a language (or the detector) through the slot.
async fn load_engine(
    app: &AppHandle,
    chosen: Option<Language>,
) -> Result<Arc<dyn SpeechEngine>, String> {
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let st = app2.state::<AppState>();
        match &chosen {
            Some(l) => load_language(&st.slot, &st.models, l, ASR_THREADS),
            None => load_detector(&st.slot, &st.models, ASR_THREADS as usize),
        }
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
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
    let chosen = chosen_language(&state, &language)?;
    if state.starting.swap(true, Ordering::SeqCst) {
        return Err("A recording is already starting.".into());
    }
    let _starting = StartingGuard(&state.starting);
    // Checked after `starting` is set, so an import can't begin in between.
    if state.importing() {
        return Err(
            "A file is being imported. Wait for it to finish, or cancel it, before recording."
                .into(),
        );
    }
    state.generation.fetch_add(1, Ordering::SeqCst);
    let mut notices = vec![];

    notices.extend(stop_running_notes(&state, "this recording").await?);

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
    let engine = load_engine(&app, chosen.clone()).await?;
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
        told_no_upload: false,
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
    let told_no_upload = active.told_no_upload;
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
    if told_no_upload && let Err(e) = state.meetings.mark_told_no_upload(&id) {
        log::warn!("could not record the consent message on {id}: {e}");
    }
    after_meeting(&app, &id);
    Ok(id)
}

/// After a recording or an import: notes on this Mac if chosen, then the
/// audio storage choice on a background thread.
fn after_meeting(app: &AppHandle, id: &str) {
    let state = app.state::<AppState>();
    // Notes on this Mac, if chosen: the speech model is freed right away for
    // them (one model at a time). Cloud notes are never automatic: each send
    // is approved first.
    let settings = state.settings.lock().unwrap().notes.clone();
    let has_lines = state.meetings.read(id).is_some_and(|m| !m.lines.is_empty());
    if settings.auto_after_recording && has_lines && installed(&state, &settings.local_model) {
        if let Err(e) = start_notes(
            app,
            id,
            Engine::Local(settings.local_model),
            settings.language,
        ) {
            notify(app, "warning", e, None);
            schedule_unload(app);
        }
    } else {
        schedule_unload(app);
    }
    // Compress or delete the audio, as chosen in Settings.
    let policy = state.settings.lock().unwrap().audio_storage;
    let dir = state.meetings.root().join(id);
    let app = app.clone();
    std::thread::spawn(move || {
        let outcome = storage::apply(&dir, policy, &RealCodec);
        for w in outcome.warnings {
            notify(&app, "warning", w, None);
        }
        let _ = app.emit("meetings-changed", ());
    });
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

/// A cloud preview, and whether the user told the meeting nothing would be uploaded.
#[derive(Serialize)]
struct PreviewView {
    #[serde(flatten)]
    preview: Preview,
    told_no_upload: bool,
}

/// Exactly what cloud notes would send, and where, for the user to approve.
#[tauri::command]
fn notes_preview(
    state: State<'_, AppState>,
    meeting_id: String,
    language: NotesLanguage,
) -> Result<PreviewView, String> {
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
    Ok(PreviewView {
        preview: cloud::preview(&cloud, &job.cloud_request()),
        told_no_upload: told_no_upload(&state, &meeting_id),
    })
}

fn told_no_upload(state: &AppState, meeting_id: &str) -> bool {
    state
        .meetings
        .list()
        .iter()
        .any(|m| m.id == meeting_id && m.told_no_upload)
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
            // A meeting told "nothing is uploaded" always needs its own approval.
            Engine::Cloud(Consent::for_meeting(
                &cloud,
                &s.notes.cloud_trusted,
                consent_token,
                told_no_upload(&state, &meeting_id),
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
            && !st.importing()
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

// ---------------------------------------------------------------------------
// Importing audio files

/// The open panel, limited to the formats Habibi imports.
#[tauri::command]
async fn choose_import_file(app: AppHandle) -> Result<Option<String>, String> {
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("Import an audio file")
            .add_filter("Audio and video", &import::EXTENSIONS)
            .blocking_pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(picked
        .and_then(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned()))
}

/// Check a file opens and has audio, before its language is chosen.
#[tauri::command]
async fn inspect_import(path: String) -> Result<FileInfo, String> {
    // Off the main thread: AVFoundation loads tracks asynchronously.
    tauri::async_runtime::spawn_blocking(move || {
        audio_file::inspect(std::path::Path::new(&path)).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Clone, Serialize)]
struct ImportDone {
    meeting_id: Option<String>,
    error: Option<String>,
    cancelled: bool,
}

/// Imported audio goes to one Transcriber; this remembers the language
/// detection settled on, for the meeting's front matter.
struct AppFeed {
    transcriber: Transcriber,
    used: Arc<Mutex<Option<(String, String)>>>,
}

impl Feed for AppFeed {
    fn push(&mut self, samples: &[f32]) {
        Feed::push(&mut self.transcriber, samples);
    }
    fn finish(self: Box<Self>) -> Option<(String, String)> {
        self.transcriber.finish();
        self.used.lock().unwrap().take()
    }
    fn cancel(self: Box<Self>) {
        self.transcriber.cancel();
    }
}

/// Transcribe an audio file as a new meeting. Progress and the result arrive
/// as `import-progress` and `import-done` events.
#[tauri::command]
async fn start_import(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
    language: String,
) -> Result<(), String> {
    let chosen = chosen_language(&state, &language)?;
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut current = state.import.lock().unwrap();
        if current.is_some() {
            return Err("A file is already being imported.".into());
        }
        if state.recording.lock().unwrap().is_some() || state.starting.load(Ordering::SeqCst) {
            return Err("Stop the recording before importing a file.".into());
        }
        *current = Some(ImportRun {
            cancel: cancel.clone(),
        });
    }
    let clear = |st: &AppState| *st.import.lock().unwrap() = None;
    state.generation.fetch_add(1, Ordering::SeqCst);
    if let Some(n) = stop_running_notes(&state, "this import")
        .await
        .inspect_err(|_| clear(&state))?
    {
        let _ = app.emit("notice", n);
    }
    if state.slot.loaded().is_none()
        && let Some(w) = memory::low_memory_warning(&memory::current(), memory::LOW_MEMORY_BYTES)
    {
        notify(&app, "warning", w, None);
    }
    let engine = match load_engine(&app, chosen.clone()).await {
        Ok(e) => e,
        Err(e) => {
            clear(&state);
            schedule_unload(&app);
            return Err(e);
        }
    };
    let mut config = match &chosen {
        Some(l) => l.pipeline_config(),
        None => PipelineConfig::for_detection(),
    };
    // Nobody watches a file being imported line by line: no interim decodes.
    config.interim_every_s = 0.0;
    let routing = Routing {
        resolver: resolver(&app),
        detect_candidates: languages_view(&state)
            .detectable
            .iter()
            .map(|s| s.to_string())
            .collect(),
        detect_after_s: languages::DETECT_AFTER_S,
    };
    let vad = state.models.model_dir(&catalogue::silero_vad());
    let app2 = app.clone();
    std::thread::Builder::new()
        .name("habibi-import".into())
        .spawn(move || {
            let st = app2.state::<AppState>();
            let path = std::path::PathBuf::from(&path);
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let model = engine.model_id().to_string();
            let result = audio_file::open(&path)
                .map_err(|e| ImportError::Failed(format!("{e} Nothing was saved.")))
                .and_then(|mut source| {
                    import::run(
                        &st.meetings,
                        source.as_mut(),
                        ImportRequest {
                            original_name: &name,
                            language: &language,
                            model: &model,
                        },
                        |dir| {
                            let dir = dir.to_path_buf();
                            let used: Arc<Mutex<Option<(String, String)>>> = Arc::default();
                            let mut routing = routing;
                            let inner = routing.resolver.clone();
                            let used_r = used.clone();
                            routing.resolver = Arc::new(move |target| {
                                let (lang, engine) = inner(target)?;
                                *used_r.lock().unwrap() =
                                    Some((lang.clone(), engine.model_id().to_string()));
                                Ok((lang, engine))
                            });
                            let events = app2.clone();
                            let transcriber = Transcriber::start_with(
                                engine,
                                Some(routing),
                                &vad,
                                config,
                                move |ev| match ev {
                                    PipelineEvent::Segment(seg) => {
                                        if let Err(e) = append_line_as(&dir, &seg, IMPORT_SPEAKER) {
                                            notify(
                                                &events,
                                                "error",
                                                format!("Could not save the transcript: {e}"),
                                                None,
                                            );
                                        }
                                    }
                                    PipelineEvent::Error { message } => {
                                        notify(&events, "error", message, None)
                                    }
                                    PipelineEvent::Language { id, detected } => {
                                        let _ = events.emit(
                                            "import-language",
                                            LanguageChanged { id, detected },
                                        );
                                    }
                                },
                            )
                            .map_err(|e| e.to_string())?;
                            Ok(Box::new(AppFeed { transcriber, used }) as Box<dyn Feed>)
                        },
                        &cancel,
                        &|p: ImportProgress| {
                            let _ = app2.emit("import-progress", p);
                        },
                    )
                });
            *st.import.lock().unwrap() = None;
            let done = match result {
                Ok(id) => {
                    let _ = app2.emit(
                        "import-done",
                        ImportDone {
                            meeting_id: Some(id.clone()),
                            error: None,
                            cancelled: false,
                        },
                    );
                    after_meeting(&app2, &id);
                    return;
                }
                Err(ImportError::Cancelled) => ImportDone {
                    meeting_id: None,
                    error: None,
                    cancelled: true,
                },
                Err(ImportError::Failed(m)) => ImportDone {
                    meeting_id: None,
                    error: Some(m),
                    cancelled: false,
                },
            };
            schedule_unload(&app2);
            let _ = app2.emit("import-done", done);
        })
        .map_err(|e| {
            clear(&state);
            e.to_string()
        })?;
    Ok(())
}

/// Stop the import; `import-done` follows once its folder is removed.
#[tauri::command]
fn cancel_import(state: State<'_, AppState>) {
    if let Some(run) = state.import.lock().unwrap().as_ref() {
        run.cancel.store(true, Ordering::SeqCst);
    }
}

// ---------------------------------------------------------------------------
// The consent message and audio storage

#[derive(Serialize)]
struct ConsentDefault {
    language: &'static str,
    name: &'static str,
    text: &'static str,
}

#[derive(Serialize)]
struct GeneralView {
    consent: ConsentSettings,
    audio_storage: AudioStorage,
    /// Cloud notes are set up, so the defaults don't promise that nothing is uploaded.
    cloud_ready: bool,
    defaults: Vec<ConsentDefault>,
}

fn general_view(state: &AppState) -> GeneralView {
    let cloud_ready = state.cloud_ready();
    let s = state.settings.lock().unwrap();
    GeneralView {
        consent: s.consent.clone(),
        audio_storage: s.audio_storage,
        cloud_ready,
        defaults: consent::LANGUAGES
            .iter()
            .map(|(language, name)| ConsentDefault {
                language,
                name,
                text: consent::default_message(language, cloud_ready),
            })
            .collect(),
    }
}

#[tauri::command]
fn general_settings(state: State<'_, AppState>) -> GeneralView {
    general_view(&state)
}

#[tauri::command]
fn set_general_settings(
    state: State<'_, AppState>,
    consent: ConsentSettings,
    audio_storage: AudioStorage,
) -> Result<GeneralView, String> {
    if !consent::is_language(&consent.language)
        || consent.custom.keys().any(|l| !consent::is_language(l))
    {
        return Err("Unknown language for the message.".into());
    }
    {
        let mut s = state.settings.lock().unwrap();
        let mut c = ConsentSettings {
            custom: Default::default(),
            ..consent.clone()
        };
        for (lang, text) in &consent.custom {
            c.set_custom(lang, text);
        }
        s.consent = c;
        s.audio_storage = audio_storage;
        s.save(&state.settings_path).map_err(|e| e.to_string())?;
    }
    Ok(general_view(&state))
}

/// The message as it would be copied.
#[tauri::command]
fn consent_message(state: State<'_, AppState>, language: String) -> consent::Message {
    let cloud_ready = state.cloud_ready();
    let c = state.settings.lock().unwrap().consent.clone();
    consent::message(&c, &language, cloud_ready)
}

/// Copy the message to the clipboard, only when the user presses Copy. It is
/// never sent anywhere. If it says nothing is uploaded, the meeting being
/// recorded remembers that, so a later cloud send reminds the user.
#[tauri::command]
fn copy_consent(state: State<'_, AppState>, language: String) -> Result<consent::Message, String> {
    let cloud_ready = state.cloud_ready();
    let c = state.settings.lock().unwrap().consent.clone();
    let m = consent::copy(
        &clipboard::Pasteboard::general(),
        &c,
        &language,
        cloud_ready,
    )?;
    if m.promises_no_upload
        && let Some(active) = state.recording.lock().unwrap().as_mut()
    {
        active.told_no_upload = true;
    }
    Ok(m)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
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
                import: Mutex::new(None),
            });
            // File → Import Audio File… (⌘O), added to the standard menus.
            let menu = Menu::default(app.handle())?;
            let item = MenuItem::with_id(
                app,
                "import-audio",
                "Import Audio File…",
                true,
                Some("CmdOrCtrl+O"),
            )?;
            for entry in menu.items()? {
                if let MenuItemKind::Submenu(sub) = entry
                    && sub.text()? == "File"
                {
                    sub.prepend(&item)?;
                }
            }
            app.set_menu(menu)?;
            app.on_menu_event(|app, event| {
                if event.id() == "import-audio" {
                    let _ = app.emit("menu-import", ());
                }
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
                    && !st.importing()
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
            choose_import_file,
            inspect_import,
            start_import,
            cancel_import,
            general_settings,
            set_general_settings,
            consent_message,
            copy_consent,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Habibi");
}
