//! A recording session: audio in, WAV files and transcript out.
//!
//! Capture callbacks hand 16 kHz mono chunks to [`AudioSink::send`], which never
//! blocks. One session thread writes the WAV files and runs voice activity
//! detection; the speech worker writes final lines to transcript.md as they arrive.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Instant;

use crate::audio::StreamKind;
use crate::engine::SpeechEngine;
use crate::meeting::{MeetingStore, Recording, append_line};
use crate::pipeline::{LanguageSwitch, PipelineConfig, PipelineEvent, Routing, Transcriber};

pub struct AudioChunk {
    pub stream: StreamKind,
    pub samples: Vec<f32>,
}

/// Cloneable, non-blocking handle the capture threads send audio to.
#[derive(Clone)]
pub struct AudioSink {
    tx: SyncSender<AudioChunk>,
    dropped: Arc<AtomicU64>,
}

impl AudioSink {
    /// Never blocks an audio callback: if the session thread is behind, the chunk
    /// is dropped and counted.
    pub fn send(&self, stream: StreamKind, samples: Vec<f32>) {
        match self.tx.try_send(AudioChunk { stream, samples }) {
            Ok(()) | Err(TrySendError::Disconnected(_)) => {}
            Err(TrySendError::Full(_)) => {
                self.dropped.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}

pub struct Session {
    sink: Option<AudioSink>,
    switch: LanguageSwitch,
    thread: Option<JoinHandle<std::io::Result<PathBuf>>>,
    started: Instant,
    id: String,
    dir: PathBuf,
}

impl Session {
    /// Create the meeting folder and start transcribing.
    ///
    /// `language` is the meeting language id, or "auto" when `engine` is the
    /// language detector. With `routing`, the language can change mid-meeting.
    pub fn start(
        store: &MeetingStore,
        engine: Arc<dyn SpeechEngine>,
        language: &str,
        routing: Option<Routing>,
        vad_dir: &std::path::Path,
        config: PipelineConfig,
        on_event: impl Fn(PipelineEvent) + Send + Sync + 'static,
    ) -> Result<Self, String> {
        let recording = store
            .create(chrono::Local::now(), language, engine.model_id())
            .map_err(|e| format!("Could not create the meeting folder: {e}"))?;
        let dir = recording.dir().to_path_buf();
        let id = recording.id();
        let md_dir = dir.clone();
        let on_event = Arc::new(on_event);
        let forward = on_event.clone();
        // The language (and model) actually used, for the front matter.
        let used: Arc<Mutex<Option<(String, String)>>> = Arc::default();
        let used_w = used.clone();
        // Remember which model each language change loaded.
        let routing = routing.map(|mut r| {
            let inner = r.resolver.clone();
            let used_r = used.clone();
            r.resolver = Arc::new(move |target| {
                let (lang, engine) = inner(target)?;
                *used_r.lock().unwrap() = Some((lang.clone(), engine.model_id().to_string()));
                Ok((lang, engine))
            });
            r
        });
        let transcriber = Transcriber::start_with(engine, routing, vad_dir, config, move |ev| {
            if let PipelineEvent::Segment(seg) = &ev
                && let Err(e) = append_line(&md_dir, seg)
            {
                forward(PipelineEvent::Error {
                    message: format!("Could not save the transcript: {e}"),
                });
            }
            forward(ev);
        })
        .map_err(|e| e.to_string())?;
        let switch = transcriber.switch();

        // About 20 s of audio at 100 ms chunks for both streams.
        let (tx, rx) = sync_channel::<AudioChunk>(400);
        let dropped = Arc::new(AtomicU64::new(0));
        let thread = std::thread::Builder::new()
            .name("habibi-session".into())
            .spawn(move || session_loop(rx, recording, transcriber, on_event, used_w))
            .map_err(|e| e.to_string())?;
        Ok(Self {
            sink: Some(AudioSink { tx, dropped }),
            switch,
            thread: Some(thread),
            started: Instant::now(),
            id,
            dir,
        })
    }

    pub fn sink(&self) -> AudioSink {
        self.sink.clone().expect("session running")
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn dir(&self) -> &std::path::Path {
        &self.dir
    }

    /// Switch the meeting to another language for the rest of the recording.
    /// The new model loads in the background; a `Language` event confirms it.
    pub fn set_language(&self, language_id: &str) {
        self.switch.request(language_id);
    }

    pub fn elapsed_s(&self) -> u64 {
        self.started.elapsed().as_secs()
    }

    /// Stop: the capture side must have dropped its sinks first (or be about to).
    /// Waits for the last speech to be transcribed and saved.
    pub fn stop(mut self) -> std::io::Result<PathBuf> {
        self.sink = None;
        let thread = self.thread.take().expect("running");
        thread
            .join()
            .map_err(|_| std::io::Error::other("session thread panicked"))?
    }
}

fn session_loop(
    rx: Receiver<AudioChunk>,
    mut recording: Recording,
    mut transcriber: Transcriber,
    on_event: Arc<impl Fn(PipelineEvent) + Send + Sync + 'static>,
    used: Arc<Mutex<Option<(String, String)>>>,
) -> std::io::Result<PathBuf> {
    let started = Instant::now();
    let mut write_failed = false;
    // Ends when every sink (the session's and the capture threads') is dropped.
    while let Ok(chunk) = rx.recv() {
        if let Err(e) = recording.write_audio(chunk.stream, &chunk.samples)
            && !write_failed
        {
            write_failed = true;
            on_event(PipelineEvent::Error {
                message: format!("Could not save the audio: {e}"),
            });
        }
        transcriber.push(chunk.stream, &chunk.samples);
    }
    transcriber.finish();
    if let Some((language, model)) = used.lock().unwrap().take() {
        recording.set_language(&language, &model);
    }
    recording.finish(started.elapsed().as_secs())
}
