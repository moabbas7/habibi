//! Importing an audio file (a WhatsApp voice note, a recording from a phone,
//! the sound of a video) as a meeting.
//!
//! The file is decoded to 16 kHz mono a chunk at a time (`AudioSource`, from
//! `habibi_audio::file`), saved as the meeting's `audio.wav` and fed through
//! the same transcription as a recording (`Feed`, a `Transcriber`), with the
//! same packs and one model at a time. Nothing is held whole in memory.
//!
//! A cancelled or failed import removes the folder it created, and only that.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::audio::{SAMPLE_RATE, StreamKind};
use crate::meeting::MeetingStore;
use crate::pipeline::Transcriber;

/// The file types Habibi imports.
pub const EXTENSIONS: [&str; 7] = ["opus", "ogg", "m4a", "mp3", "wav", "mp4", "mov"];

const SUPPORTED: &str = "Habibi can import .opus and .ogg (WhatsApp voice notes), .m4a, .mp3 and .wav files, and the sound of .mp4 and .mov videos.";

/// Why a file can't be imported, in words for the user.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum DecodeError {
    #[error("{SUPPORTED} This file is {0}.")]
    Unsupported(String),
    #[error(
        "This .ogg file holds {0} audio, not Opus. Habibi imports Ogg files with Opus audio, as WhatsApp voice notes are."
    )]
    NotOpus(String),
    #[error("This file has no sound to transcribe: it has no audio track.")]
    NoAudio,
    #[error(
        "This file couldn't be read. It may be damaged, or not the kind of file its name says ({0})."
    )]
    Damaged(String),
    #[error("This file is empty: it holds no audio.")]
    Empty,
    #[error("The file couldn't be opened ({0}).")]
    Io(String),
}

/// Refuse a file by its name before opening it.
pub fn check_extension(path: &Path) -> Result<(), DecodeError> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if EXTENSIONS.contains(&ext.as_str()) {
        Ok(())
    } else if ext.is_empty() {
        Err(DecodeError::Unsupported(
            "a file without an extension".into(),
        ))
    } else {
        Err(DecodeError::Unsupported(format!("a .{ext} file")))
    }
}

/// A decoded file, read a chunk at a time as 16 kHz mono.
pub trait AudioSource {
    /// The length, if the file says.
    fn duration_s(&self) -> Option<f64>;
    /// The next chunk, or None at the end.
    fn next_chunk(&mut self) -> Result<Option<Vec<f32>>, DecodeError>;
}

/// Where the decoded audio goes to be transcribed.
pub trait Feed {
    fn push(&mut self, samples: &[f32]);
    /// Transcribe what is left; returns the language and model finally used
    /// if they changed (automatic detection).
    fn finish(self: Box<Self>) -> Option<(String, String)>;
    /// Stop without transcribing what is queued.
    fn cancel(self: Box<Self>);
}

/// Imported audio goes in as one stream.
impl Feed for Transcriber {
    fn push(&mut self, samples: &[f32]) {
        Transcriber::push(self, StreamKind::Others, samples);
    }
    fn finish(self: Box<Self>) -> Option<(String, String)> {
        Transcriber::finish(*self);
        None
    }
    fn cancel(self: Box<Self>) {
        Transcriber::cancel(*self);
    }
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub struct ImportProgress {
    pub done_s: f64,
    pub total_s: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ImportError {
    Cancelled,
    Failed(String),
}

/// What is being imported.
pub struct ImportRequest<'a> {
    pub original_name: &'a str,
    /// The meeting language id, or "auto".
    pub language: &'a str,
    pub model: &'a str,
}

/// Import a decoded file as a meeting and return its id.
///
/// `make_feed` gets the new meeting's folder and starts the transcription
/// (which writes the lines there).
pub fn run(
    store: &MeetingStore,
    source: &mut dyn AudioSource,
    req: ImportRequest<'_>,
    make_feed: impl FnOnce(&Path) -> Result<Box<dyn Feed>, String>,
    cancel: &AtomicBool,
    progress: &dyn Fn(ImportProgress),
) -> Result<String, ImportError> {
    let mut meeting = store
        .create_import(
            chrono::Local::now(),
            req.language,
            req.model,
            req.original_name,
        )
        .map_err(|e| ImportError::Failed(format!("Could not create the meeting folder: {e}")))?;
    let mut feed = match make_feed(meeting.dir()) {
        Ok(f) => f,
        Err(e) => {
            meeting.discard();
            return Err(ImportError::Failed(e));
        }
    };
    let total_s = source.duration_s();
    let mut done: u64 = 0;
    let mut last = Instant::now();
    let fail = |feed: Box<dyn Feed>, meeting: crate::meeting::ImportedMeeting, e: ImportError| {
        feed.cancel();
        meeting.discard();
        Err(e)
    };
    loop {
        if cancel.load(Ordering::SeqCst) {
            return fail(feed, meeting, ImportError::Cancelled);
        }
        match source.next_chunk() {
            Ok(Some(chunk)) => {
                if let Err(e) = meeting.write_audio(&chunk) {
                    return fail(
                        feed,
                        meeting,
                        ImportError::Failed(format!("Could not save the audio: {e}")),
                    );
                }
                feed.push(&chunk);
                done += chunk.len() as u64;
                if last.elapsed() >= Duration::from_millis(250) {
                    last = Instant::now();
                    progress(ImportProgress {
                        done_s: done as f64 / SAMPLE_RATE as f64,
                        total_s,
                    });
                }
            }
            Ok(None) => break,
            Err(e) => {
                let at = done as f64 / SAMPLE_RATE as f64;
                let msg = if done > 0 {
                    format!(
                        "{e} It stopped at {}. Nothing was saved.",
                        crate::meeting::format_time((at * 1000.0) as u64)
                    )
                } else {
                    format!("{e} Nothing was saved.")
                };
                return fail(feed, meeting, ImportError::Failed(msg));
            }
        }
    }
    if done == 0 {
        return fail(
            feed,
            meeting,
            ImportError::Failed(format!("{} Nothing was saved.", DecodeError::Empty)),
        );
    }
    if let Some((language, model)) = feed.finish() {
        meeting.set_language(&language, &model);
    }
    let duration_s = done / SAMPLE_RATE as u64;
    progress(ImportProgress {
        done_s: done as f64 / SAMPLE_RATE as f64,
        total_s,
    });
    let id = meeting.id();
    meeting
        .finish(duration_s)
        .map_err(|e| ImportError::Failed(format!("Could not save the meeting: {e}")))?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meeting::{IMPORT_SPEAKER, append_line_as};
    use crate::pipeline::Segment;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    /// Ten 1 s chunks of a tone; optionally fails at one, or cancels at one.
    struct FakeSource {
        chunks: usize,
        next: usize,
        fail_at: Option<usize>,
        cancel_at: Option<(usize, Arc<AtomicBool>)>,
    }

    impl FakeSource {
        fn new() -> Self {
            Self {
                chunks: 10,
                next: 0,
                fail_at: None,
                cancel_at: None,
            }
        }
    }

    impl AudioSource for FakeSource {
        fn duration_s(&self) -> Option<f64> {
            Some(self.chunks as f64)
        }
        fn next_chunk(&mut self) -> Result<Option<Vec<f32>>, DecodeError> {
            if self.fail_at == Some(self.next) {
                return Err(DecodeError::Damaged("bad packet".into()));
            }
            if let Some((at, flag)) = &self.cancel_at
                && *at == self.next
            {
                flag.store(true, Ordering::SeqCst);
            }
            if self.next == self.chunks {
                return Ok(None);
            }
            self.next += 1;
            Ok(Some(vec![0.2; SAMPLE_RATE as usize]))
        }
    }

    /// Writes one line per pushed second, as the transcriber would.
    struct FakeFeed {
        dir: PathBuf,
        seconds: u64,
        log: Arc<Mutex<Vec<&'static str>>>,
    }

    impl Feed for FakeFeed {
        fn push(&mut self, samples: &[f32]) {
            let seg = Segment {
                id: self.seconds,
                stream: StreamKind::Others,
                start_ms: self.seconds * 1000,
                end_ms: self.seconds * 1000 + 1000,
                text: format!("second {}", self.seconds),
                is_final: true,
            };
            append_line_as(&self.dir, &seg, IMPORT_SPEAKER).unwrap();
            self.seconds += samples.len() as u64 / SAMPLE_RATE as u64;
        }
        fn finish(self: Box<Self>) -> Option<(String, String)> {
            self.log.lock().unwrap().push("finish");
            Some(("hi".into(), "indicconformer-hi".into()))
        }
        fn cancel(self: Box<Self>) {
            self.log.lock().unwrap().push("cancel");
        }
    }

    fn import(
        store: &MeetingStore,
        src: &mut FakeSource,
        cancel: &AtomicBool,
    ) -> (
        Result<String, ImportError>,
        Vec<&'static str>,
        Vec<ImportProgress>,
    ) {
        let log: Arc<Mutex<Vec<&'static str>>> = Arc::default();
        let l = log.clone();
        let seen = Mutex::new(vec![]);
        let r = run(
            store,
            src,
            ImportRequest {
                original_name: "voice note.opus",
                language: "auto",
                model: "detector",
            },
            |dir| {
                Ok(Box::new(FakeFeed {
                    dir: dir.to_path_buf(),
                    seconds: 0,
                    log: l,
                }) as Box<dyn Feed>)
            },
            cancel,
            &|p| seen.lock().unwrap().push(p),
        );
        let log = log.lock().unwrap().clone();
        (r, log, seen.into_inner().unwrap())
    }

    #[test]
    fn saves_an_imported_meeting() {
        let tmp = tempfile::tempdir().unwrap();
        let store = MeetingStore::new(tmp.path());
        let (r, log, progress) = import(&store, &mut FakeSource::new(), &AtomicBool::new(false));
        let id = r.unwrap();
        assert_eq!(log, ["finish"]);
        let m = store.read(&id).unwrap();
        assert_eq!(m.summary.imported_from.as_deref(), Some("voice note.opus"));
        assert_eq!(m.summary.duration_s, Some(10));
        // The language detection settled on, not "auto".
        assert_eq!(m.summary.language, "hi");
        assert_eq!(m.lines.len(), 10);
        assert!(m.lines.iter().all(|l| l.speaker == "Speaker"));
        // About 320 KB of 16-bit audio, plus the transcript.
        assert!(m.summary.disk_bytes > 320_000);
        let last = progress.last().unwrap();
        assert_eq!(last.done_s, 10.0);
        assert_eq!(last.total_s, Some(10.0));
        assert!(m.summary.path.join("audio.wav").exists());
    }

    #[test]
    fn cancelling_leaves_nothing_behind() {
        let tmp = tempfile::tempdir().unwrap();
        let store = MeetingStore::new(tmp.path());
        // An earlier meeting must survive.
        store
            .create(chrono::Local::now(), "en", "m")
            .unwrap()
            .finish(1)
            .unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let mut src = FakeSource::new();
        src.cancel_at = Some((4, cancel.clone()));
        let (r, log, _) = import(&store, &mut src, &cancel);
        assert_eq!(r, Err(ImportError::Cancelled));
        assert_eq!(log, ["cancel"]);
        assert!(src.next < 10, "decoding stopped early");
        let left: Vec<_> = std::fs::read_dir(tmp.path()).unwrap().collect();
        assert_eq!(left.len(), 1);
        assert_eq!(store.list().len(), 1);
    }

    #[test]
    fn a_file_damaged_partway_is_not_saved() {
        let tmp = tempfile::tempdir().unwrap();
        let store = MeetingStore::new(tmp.path());
        let mut src = FakeSource::new();
        src.fail_at = Some(3);
        let (r, log, _) = import(&store, &mut src, &AtomicBool::new(false));
        let Err(ImportError::Failed(msg)) = r else {
            panic!("{r:?}")
        };
        assert!(msg.contains("may be damaged"), "{msg}");
        assert!(msg.contains("00:00:03"), "{msg}");
        assert!(msg.ends_with("Nothing was saved."), "{msg}");
        assert_eq!(log, ["cancel"]);
        assert!(store.list().is_empty());
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 0);
    }

    #[test]
    fn an_empty_file_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let store = MeetingStore::new(tmp.path());
        let mut src = FakeSource::new();
        src.chunks = 0;
        let (r, _, _) = import(&store, &mut src, &AtomicBool::new(false));
        assert!(matches!(r, Err(ImportError::Failed(m)) if m.contains("empty")));
        assert!(store.list().is_empty());
    }

    #[test]
    fn extensions() {
        for ok in [
            "a.opus", "b.OGG", "c.m4a", "d.mp3", "e.wav", "f.MP4", "g.mov",
        ] {
            assert!(check_extension(Path::new(ok)).is_ok(), "{ok}");
        }
        let e = check_extension(Path::new("notes.txt")).unwrap_err();
        assert!(e.to_string().contains("This file is a .txt file."), "{e}");
        assert!(e.to_string().contains(".opus"));
        assert!(check_extension(Path::new("noext")).is_err());
    }
}
