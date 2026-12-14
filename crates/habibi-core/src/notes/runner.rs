//! Writing a meeting's notes, start to finish.
//!
//! The order matters on an 8 GB Mac (research §10): the speech model is freed
//! (and confirmed gone) before the notes model loads, and free memory is
//! checked in between, so only one model is ever loaded.

use std::ops::Range;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use chrono::Local;
use serde::Serialize;

use super::backend::{BackendError, GenRequest, NotesBackend, Stopper};
use super::{Draft, Item, Notes, NotesLanguage, NotesMeta, verify};
use crate::engine::ModelSlot;
use crate::meeting::TranscriptLine;
use crate::models::CancelFlag;

/// What the notes are about and in which language.
#[derive(Debug, Clone)]
pub struct NotesJob {
    pub lines: Vec<TranscriptLine>,
    /// The meeting language id ("ar-eg", …).
    pub meeting_language: String,
    pub language: NotesLanguage,
}

impl NotesJob {
    pub fn instruction(&self) -> (String, String) {
        super::language_instruction(&self.meeting_language, self.language)
    }

    /// The one request a cloud service gets: the whole meeting. The preview
    /// the user approves is built from this, byte for byte.
    pub fn cloud_request(&self) -> GenRequest {
        self.request(0..self.lines.len(), super::cloud::CLOUD_MAX_TOKENS, None)
    }

    /// The request for one part of the transcript.
    pub fn request(
        &self,
        range: Range<usize>,
        max_tokens: u32,
        grammar: Option<&'static str>,
    ) -> GenRequest {
        GenRequest {
            system: super::SYSTEM.into(),
            user: super::notes_prompt(&self.lines, range, &self.instruction().0),
            grammar,
            max_tokens,
        }
    }
}

/// Progress, for the interface.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "stage", rename_all = "snake_case")]
pub enum Stage {
    /// Freeing the speech model.
    Unloading,
    /// Starting the notes model.
    Loading,
    Writing {
        part: usize,
        parts: usize,
        tokens: u32,
    },
    /// Combining the summaries of a long meeting's parts.
    Combining,
    /// Checking names, dates and numbers against the transcript.
    Checking,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum RunError {
    #[error("Cancelled.")]
    Cancelled,
    #[error("{0}")]
    Failed(String),
}

impl From<BackendError> for RunError {
    fn from(e: BackendError) -> Self {
        match e {
            BackendError::Cancelled => RunError::Cancelled,
            e => RunError::Failed(e.to_string()),
        }
    }
}

/// Shared with the thread running a job, so it can be cancelled.
#[derive(Clone, Default)]
pub struct RunControl {
    cancel: CancelFlag,
    stopper: Arc<Mutex<Option<Stopper>>>,
}

impl RunControl {
    pub fn cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    fn set_stopper(&self, s: Stopper) {
        *self.stopper.lock().unwrap() = Some(s);
        // Cancelled while the model was loading.
        if self.cancelled() {
            self.stop_backend();
        }
    }

    fn stop_backend(&self) {
        if let Some(s) = self.stopper.lock().unwrap().as_ref() {
            s();
        }
    }

    pub fn cancel(&self) {
        self.cancel.cancel();
        self.stop_backend();
    }
}

/// A notes job running on its own thread.
pub struct NotesTask {
    control: RunControl,
    handle: Option<JoinHandle<()>>,
}

impl NotesTask {
    pub fn spawn(f: impl FnOnce(RunControl) + Send + 'static) -> Self {
        let control = RunControl::default();
        let c = control.clone();
        let handle = std::thread::Builder::new()
            .name("habibi-notes".into())
            .spawn(move || f(c))
            .expect("spawn notes thread");
        Self {
            control,
            handle: Some(handle),
        }
    }

    pub fn is_finished(&self) -> bool {
        self.handle.as_ref().is_none_or(|h| h.is_finished())
    }

    /// Stop the job and wait until its model is gone (the worker process has
    /// exited). Called before a speech model may load.
    pub fn cancel_and_wait(mut self) {
        self.control.cancel();
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

/// Free the speech model and confirm it is gone. A recording that just
/// stopped may still hold it for a moment, so wait a little.
pub fn free_speech_model(slot: &ModelSlot, wait: Duration) -> Result<(), RunError> {
    if slot.unload_confirmed(wait) {
        Ok(())
    } else {
        Err(RunError::Failed(
            "The speech model is still in use, so the notes model can't load yet. Try again in a moment.".into(),
        ))
    }
}

/// Run a job with a backend: free the speech model, check memory (local
/// models), start the backend, write, check facts.
///
/// - `memory` is checked before `load` is called; it returns warnings to show,
///   or an error that stops the job.
/// - `load` starts the backend only once the speech model is gone.
pub fn run(
    job: &NotesJob,
    slot: &ModelSlot,
    memory: impl FnOnce() -> Result<Vec<String>, String>,
    load: impl FnOnce() -> Result<Box<dyn NotesBackend>, String>,
    control: &RunControl,
    progress: &dyn Fn(Stage),
) -> Result<(Notes, Vec<String>), RunError> {
    if job.lines.is_empty() {
        return Err(RunError::Failed(
            "This meeting has no transcript, so there is nothing to write notes from.".into(),
        ));
    }
    progress(Stage::Unloading);
    free_speech_model(slot, Duration::from_secs(5))?;
    let warnings = memory().map_err(RunError::Failed)?;
    if control.cancelled() {
        return Err(RunError::Cancelled);
    }
    progress(Stage::Loading);
    let mut backend = load().map_err(RunError::Failed)?;
    control.set_stopper(backend.stopper());
    let draft = write(job, backend.as_mut(), control, progress)?;
    let engine = backend.name();
    let on_device = backend.on_device();
    // Free the notes model before checking: nothing else needs it.
    drop(backend);

    progress(Stage::Checking);
    let (_, text_lang) = job.instruction();
    let mut notes = Notes {
        summary: draft.summary,
        summary_flags: vec![],
        decisions: draft.decisions,
        action_items: draft.action_items,
        meta: NotesMeta {
            engine,
            on_device,
            language: job.language,
            text_lang,
            generated: Local::now(),
        },
    };
    verify::check(&mut notes, &job.lines);
    Ok((notes, warnings))
}

fn write(
    job: &NotesJob,
    backend: &mut dyn NotesBackend,
    control: &RunControl,
    progress: &dyn Fn(Stage),
) -> Result<Draft, RunError> {
    let local = backend.on_device();
    let max_tokens = if local {
        super::backend::LOCAL_MAX_TOKENS
    } else {
        super::cloud::CLOUD_MAX_TOKENS
    };
    let grammar = local.then_some(super::NOTES_GRAMMAR);
    let mut parts = if local {
        super::chunks(&job.lines, backend.chunk_budget())
    } else {
        // Exactly the request the user approved (see `NotesJob::cloud_request`).
        std::iter::once(0..job.lines.len()).collect()
    };
    let mut drafts: Vec<Draft> = vec![];
    let mut i = 0;
    while i < parts.len() {
        if control.cancelled() {
            return Err(RunError::Cancelled);
        }
        let n = parts.len();
        let report = |tokens| {
            progress(Stage::Writing {
                part: i + 1,
                parts: n,
                tokens,
            })
        };
        report(0);
        match backend.generate(&job.request(parts[i].clone(), max_tokens, grammar), &report) {
            Err(BackendError::TooLong) if parts[i].len() > 1 => {
                // The estimate was off: split this part in two and go again.
                let r = parts[i].clone();
                let mid = r.start + r.len() / 2;
                parts.splice(i..=i, [r.start..mid, mid..r.end]);
                continue;
            }
            Err(BackendError::TooLong) => {
                return Err(RunError::Failed(
                    "One transcript line is too long for the notes model.".into(),
                ));
            }
            Err(e) => return Err(e.into()),
            Ok(out) => {
                let d = super::parse_output(&out.text, out.finish)
                    .map_err(|e| RunError::Failed(e.to_string()))?;
                drafts.push(d);
            }
        }
        i += 1;
    }
    if drafts.len() == 1 {
        return Ok(drafts.remove(0));
    }
    // A long meeting: one summary from the parts' summaries.
    progress(Stage::Combining);
    let summaries: Vec<String> = drafts
        .iter()
        .map(|d| d.summary.clone())
        .filter(|s| !s.is_empty())
        .collect();
    let req = GenRequest {
        system: super::SYSTEM.into(),
        user: super::merge_prompt(&summaries, &job.instruction().0),
        grammar: local.then_some(super::SUMMARY_GRAMMAR),
        max_tokens: 1024,
    };
    let out = backend.generate(&req, &|_| {})?;
    let summary =
        super::parse_summary(&out.text, out.finish).map_err(|e| RunError::Failed(e.to_string()))?;
    let mut merged = Draft {
        summary,
        ..Default::default()
    };
    for d in drafts {
        merged.decisions.extend(d.decisions);
        merged.action_items.extend::<Vec<Item>>(d.action_items);
    }
    Ok(merged)
}

#[cfg(test)]
mod tests {
    use super::super::Finish;
    use super::super::backend::GenOutput;
    use super::*;
    use crate::engine::{EngineError, SpeechEngine};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    /// Counts its own live engines, so parallel tests don't share a count.
    struct Speech(Arc<AtomicUsize>);
    impl SpeechEngine for Speech {
        fn model_id(&self) -> &str {
            "parakeet"
        }
        fn transcribe(&self, _: &[f32]) -> Result<String, EngineError> {
            Ok(String::new())
        }
    }
    impl Drop for Speech {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::SeqCst);
        }
    }
    fn speech(live: &Arc<AtomicUsize>) -> Arc<dyn SpeechEngine> {
        live.fetch_add(1, Ordering::SeqCst);
        Arc::new(Speech(live.clone()))
    }

    /// A fake local model answering with canned text.
    struct Fake {
        answers: Vec<(String, Finish)>,
        live: Arc<AtomicBool>,
        stopped: Arc<AtomicBool>,
        block: bool,
    }
    impl Drop for Fake {
        fn drop(&mut self) {
            self.live.store(false, Ordering::SeqCst);
        }
    }
    impl NotesBackend for Fake {
        fn name(&self) -> String {
            "Fake".into()
        }
        fn on_device(&self) -> bool {
            true
        }
        fn chunk_budget(&self) -> usize {
            usize::MAX
        }
        fn generate(&mut self, _: &GenRequest, _: &dyn Fn(u32)) -> Result<GenOutput, BackendError> {
            while self.block && !self.stopped.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(5));
            }
            if self.stopped.load(Ordering::SeqCst) {
                return Err(BackendError::Cancelled);
            }
            let (text, finish) = self.answers.remove(0);
            Ok(GenOutput { text, finish })
        }
        fn stopper(&self) -> Stopper {
            let s = self.stopped.clone();
            Box::new(move || s.store(true, Ordering::SeqCst))
        }
    }

    fn job() -> NotesJob {
        NotesJob {
            lines: vec![
                TranscriptLine {
                    time: "00:00:03".into(),
                    speaker: "You".into(),
                    text: "Mona, send the plan by Thursday.".into(),
                },
                TranscriptLine {
                    time: "00:00:09".into(),
                    speaker: "Others".into(),
                    text: "Sure, Thursday.".into(),
                },
            ],
            meeting_language: "en".into(),
            language: NotesLanguage::English,
        }
    }

    const GOOD: &str = r#"{"summary": "Mona will send the plan.", "decisions": [], "action_items": [{"task": "Send the plan", "owner": "Mona", "due": "Thursday", "lines": [1]}]}"#;

    fn fake(answers: Vec<(&str, Finish)>, live: &Arc<AtomicBool>) -> Box<dyn NotesBackend> {
        live.store(true, Ordering::SeqCst);
        Box::new(Fake {
            answers: answers
                .into_iter()
                .map(|(a, f)| (a.to_string(), f))
                .collect(),
            live: live.clone(),
            stopped: Default::default(),
            block: false,
        })
    }

    /// Transcription → notes: the speech model is gone (slot empty, no live
    /// engine) before the notes model starts, and the notes model is gone
    /// when the job returns.
    #[test]
    fn speech_model_is_freed_before_the_notes_model_loads() {
        let slot = ModelSlot::new();
        let speech_live = Arc::new(AtomicUsize::new(0));
        let engine = slot
            .get_or_load("parakeet", || Ok(speech(&speech_live)))
            .unwrap();
        let weak = Arc::downgrade(&engine);
        drop(engine); // the recording has stopped
        let live = Arc::new(AtomicBool::new(false));
        let checked_memory = AtomicBool::new(false);
        let (notes, _) = run(
            &job(),
            &slot,
            || {
                assert!(
                    weak.upgrade().is_none(),
                    "speech model still resident at the memory check"
                );
                checked_memory.store(true, Ordering::SeqCst);
                Ok(vec![])
            },
            || {
                assert!(
                    checked_memory.load(Ordering::SeqCst),
                    "memory must be checked first"
                );
                assert!(slot.loaded().is_none());
                assert_eq!(
                    speech_live.load(Ordering::SeqCst),
                    0,
                    "two models would be loaded"
                );
                Ok(fake(vec![(GOOD, Finish::Stop)], &live))
            },
            &RunControl::default(),
            &|_| {},
        )
        .unwrap();
        assert!(
            !live.load(Ordering::SeqCst),
            "notes model still loaded after the job"
        );
        assert_eq!(notes.action_items[0].owner.as_deref(), Some("Mona"));
        assert_eq!(notes.action_items[0].times, vec!["00:00:03"]);
        assert!(
            notes.action_items[0].flags.is_empty(),
            "{:?}",
            notes.action_items[0].flags
        );
    }

    #[test]
    fn refuses_while_a_recording_still_holds_the_speech_model() {
        let slot = ModelSlot::new();
        let speech_live = Arc::new(AtomicUsize::new(0));
        let held = slot
            .get_or_load("parakeet", || Ok(speech(&speech_live)))
            .unwrap();
        let loaded = AtomicBool::new(false);
        let r = run(
            &job(),
            &slot,
            || Ok(vec![]),
            || {
                loaded.store(true, Ordering::SeqCst);
                Err("must not load".into())
            },
            &RunControl::default(),
            &|_| {},
        );
        assert!(matches!(r, Err(RunError::Failed(m)) if m.contains("still in use")));
        assert!(!loaded.load(Ordering::SeqCst));
        drop(held);
    }

    #[test]
    fn low_memory_stops_before_loading() {
        let slot = ModelSlot::new();
        let r = run(
            &job(),
            &slot,
            || Err("Not enough free memory".into()),
            || panic!("must not load"),
            &RunControl::default(),
            &|_| {},
        );
        assert_eq!(
            r.unwrap_err(),
            RunError::Failed("Not enough free memory".into())
        );
    }

    #[test]
    fn empty_and_cut_off_answers_are_errors() {
        let slot = ModelSlot::new();
        for (answer, finish, says) in [
            ("", Finish::Stop, "empty"),
            (r#"{"summary": "Mona will"#, Finish::Length, "cut off"),
            (
                r#"{"summary": "", "decisions": [], "action_items": []}"#,
                Finish::Stop,
                "empty",
            ),
        ] {
            let live = Arc::new(AtomicBool::new(false));
            let r = run(
                &job(),
                &slot,
                || Ok(vec![]),
                || Ok(fake(vec![(answer, finish)], &live)),
                &RunControl::default(),
                &|_| {},
            );
            match r {
                Err(RunError::Failed(m)) => assert!(m.contains(says), "{m}"),
                other => panic!("{other:?}"),
            }
            assert!(!live.load(Ordering::SeqCst));
        }
    }

    /// Record pressed during notes: the job is cancelled and its model gone
    /// before `cancel_and_wait` returns, so the speech model can load.
    #[test]
    fn cancelling_frees_the_notes_model_before_returning() {
        let live = Arc::new(AtomicBool::new(false));
        let started = Arc::new(AtomicBool::new(false));
        let (l2, s2) = (live.clone(), started.clone());
        let result = Arc::new(Mutex::new(None));
        let r2 = result.clone();
        let task = NotesTask::spawn(move |control| {
            let slot = ModelSlot::new();
            let r = run(
                &job(),
                &slot,
                || Ok(vec![]),
                || {
                    l2.store(true, Ordering::SeqCst);
                    s2.store(true, Ordering::SeqCst);
                    Ok(Box::new(Fake {
                        answers: vec![],
                        live: l2.clone(),
                        stopped: Default::default(),
                        block: true,
                    }))
                },
                &control,
                &|_| {},
            );
            *r2.lock().unwrap() = Some(r.map(|_| ()));
        });
        while !started.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(2));
        }
        task.cancel_and_wait();
        assert!(
            !live.load(Ordering::SeqCst),
            "notes model still loaded after cancel"
        );
        assert_eq!(
            result.lock().unwrap().clone(),
            Some(Err(RunError::Cancelled))
        );
    }

    #[test]
    fn long_meetings_are_written_in_parts_and_combined() {
        struct Parts(Vec<String>);
        impl NotesBackend for Parts {
            fn name(&self) -> String {
                "Parts".into()
            }
            fn on_device(&self) -> bool {
                true
            }
            fn chunk_budget(&self) -> usize {
                60
            }
            fn generate(
                &mut self,
                req: &GenRequest,
                _: &dyn Fn(u32),
            ) -> Result<GenOutput, BackendError> {
                self.0.push(req.user.clone());
                let text = if req.user.starts_with("These are summaries") {
                    r#"{"summary": "Both parts."}"#.to_string()
                } else {
                    let n = if req.user.contains("L1 ") { 1 } else { 2 };
                    format!(
                        r#"{{"summary": "Part {n}.", "decisions": [{{"text": "Decision {n}", "lines": [{n}]}}], "action_items": []}}"#
                    )
                };
                Ok(GenOutput {
                    text,
                    finish: Finish::Stop,
                })
            }
            fn stopper(&self) -> Stopper {
                Box::new(|| {})
            }
        }
        let slot = ModelSlot::new();
        let (notes, _) = run(
            &job(),
            &slot,
            || Ok(vec![]),
            || Ok(Box::new(Parts(vec![]))),
            &RunControl::default(),
            &|_| {},
        )
        .unwrap();
        assert_eq!(notes.summary, "Both parts.");
        assert_eq!(notes.decisions.len(), 2);
        assert_eq!(notes.decisions[1].times, vec!["00:00:09"]);
    }
}
