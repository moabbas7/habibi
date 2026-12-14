//! Meetings saved on disk.
//!
//! Each meeting is a folder the user can open in Finder:
//!
//! ```text
//! ~/Documents/Habibi/2026-12-13 1405 Meeting/
//!     transcript.md   front matter + one line per final segment, written as it arrives
//!     you.wav         microphone, 16 kHz mono
//!     others.wav      system audio, 16 kHz mono
//! ```
//!
//! After the meeting the WAVs may be compressed to `you.m4a` and `others.m4a`,
//! or removed (see `storage`). An imported file becomes the same kind of folder,
//! with one `audio.wav` (or `audio.m4a`) and lines labelled "Speaker".
//!
//! The folders are the only record: the list of past meetings is read back from them.

use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

use crate::audio::{SAMPLE_RATE, StreamKind};
use crate::pipeline::Segment;

pub const TRANSCRIPT_FILE: &str = "transcript.md";
/// The speaker label for imported audio: one stream, speakers unknown.
pub const IMPORT_SPEAKER: &str = "Speaker";
/// The audio file of an imported meeting, before compression.
pub const IMPORT_AUDIO_FILE: &str = "audio.wav";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FrontMatter {
    pub title: String,
    pub started: DateTime<Local>,
    /// Seconds; absent while recording or if the app stopped unexpectedly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_s: Option<u64>,
    pub language: String,
    pub model: String,
    /// "imported" for a meeting made from an audio file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// The imported file's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_file: Option<String>,
    /// The user copied a "Let people know" message saying nothing is uploaded.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub told_no_upload: bool,
}

/// A meeting in the list.
#[derive(Debug, Clone, Serialize)]
pub struct MeetingSummary {
    /// The folder name.
    pub id: String,
    pub title: String,
    pub started: DateTime<Local>,
    pub duration_s: Option<u64>,
    /// The meeting language id ("en", "ar-eg", …), or "auto" if detection never finished.
    pub language: String,
    pub path: PathBuf,
    /// The original file name, for an imported meeting.
    pub imported_from: Option<String>,
    /// Bytes the meeting's folder uses on disk.
    pub disk_bytes: u64,
    /// The user told participants nothing would be uploaded.
    pub told_no_upload: bool,
}

/// One saved transcript line.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TranscriptLine {
    pub time: String,
    pub speaker: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct MeetingDetail {
    pub summary: MeetingSummary,
    pub lines: Vec<TranscriptLine>,
    /// The saved notes, if any have been written.
    pub notes: Option<crate::notes::Notes>,
}

pub struct MeetingStore {
    root: PathBuf,
}

impl MeetingStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Past meetings, newest first. Folders without a readable transcript are skipped.
    pub fn list(&self) -> Vec<MeetingSummary> {
        let Ok(entries) = fs::read_dir(&self.root) else {
            return vec![];
        };
        let mut out: Vec<MeetingSummary> = entries
            .flatten()
            .filter(|e| e.path().is_dir())
            .filter_map(|e| read_summary(&e.path()))
            .collect();
        out.sort_by_key(|m| std::cmp::Reverse(m.started));
        out
    }

    /// A meeting folder by id: only plain folder names inside the store.
    fn dir(&self, id: &str) -> Option<PathBuf> {
        if id.is_empty() || id.contains('/') || id.contains('\\') || id.starts_with('.') {
            return None;
        }
        Some(self.root.join(id))
    }

    pub fn read(&self, id: &str) -> Option<MeetingDetail> {
        let dir = self.dir(id)?;
        let summary = read_summary(&dir)?;
        let text = fs::read_to_string(dir.join(TRANSCRIPT_FILE)).ok()?;
        Some(MeetingDetail {
            summary,
            lines: parse_lines(&text),
            notes: crate::notes::read_section(&text),
        })
    }

    /// Put `notes` in the meeting's file, above the transcript, replacing any
    /// earlier notes. Written to a temporary file and renamed, so a crash
    /// never leaves half a file.
    pub fn save_notes(&self, id: &str, notes: &crate::notes::Notes) -> std::io::Result<()> {
        let dir = self
            .dir(id)
            .ok_or_else(|| std::io::Error::other("unknown meeting"))?;
        let path = dir.join(TRANSCRIPT_FILE);
        let text = fs::read_to_string(&path)?;
        let updated = crate::notes::with_section(&text, &crate::notes::render_section(notes));
        let tmp = path.with_extension("md.tmp");
        fs::write(&tmp, updated)?;
        fs::rename(tmp, path)
    }

    /// Record that the user told this meeting's participants nothing would be uploaded.
    pub fn mark_told_no_upload(&self, id: &str) -> std::io::Result<()> {
        let dir = self
            .dir(id)
            .ok_or_else(|| std::io::Error::other("unknown meeting"))?;
        let path = dir.join(TRANSCRIPT_FILE);
        let text = fs::read_to_string(&path)?;
        let (yaml, _) =
            split_front_matter(&text).ok_or_else(|| std::io::Error::other("no front matter"))?;
        let mut front: FrontMatter = serde_yaml::from_str(yaml).map_err(std::io::Error::other)?;
        front.told_no_upload = true;
        set_front_matter(&path, &front)
    }

    /// A new, empty folder named after `base`, numbered if it exists.
    fn new_dir(&self, base: &str) -> std::io::Result<PathBuf> {
        fs::create_dir_all(&self.root)?;
        let mut dir = self.root.join(base);
        let mut n = 2;
        while dir.exists() {
            dir = self.root.join(format!("{base} ({n})"));
            n += 1;
        }
        fs::create_dir(&dir)?;
        Ok(dir)
    }

    /// Create the folder and files for a meeting made from an audio file.
    pub fn create_import(
        &self,
        started: DateTime<Local>,
        language: &str,
        model: &str,
        original_file: &str,
    ) -> std::io::Result<ImportedMeeting> {
        let dir = self.new_dir(&format!("{} Import", started.format("%Y-%m-%d %H%M")))?;
        let front = FrontMatter {
            title: original_file.replace(['\n', '\r'], " "),
            started,
            duration_s: None,
            language: language.into(),
            model: model.into(),
            source: Some("imported".into()),
            original_file: Some(original_file.into()),
            told_no_upload: false,
        };
        let setup = || -> std::io::Result<hound::WavWriter<BufWriter<File>>> {
            fs::write(dir.join(TRANSCRIPT_FILE), render_header(&front))?;
            hound::WavWriter::create(dir.join(IMPORT_AUDIO_FILE), wav_spec())
                .map_err(std::io::Error::other)
        };
        match setup() {
            Ok(audio) => Ok(ImportedMeeting { dir, front, audio }),
            Err(e) => {
                let _ = fs::remove_dir_all(&dir);
                Err(e)
            }
        }
    }

    /// Create the folder and files for a new recording.
    pub fn create(
        &self,
        started: DateTime<Local>,
        language: &str,
        model: &str,
    ) -> std::io::Result<Recording> {
        let dir = self.new_dir(&format!("{} Meeting", started.format("%Y-%m-%d %H%M")))?;
        let front = FrontMatter {
            title: format!("Meeting, {}", started.format("%-d %b %Y, %H:%M")),
            started,
            duration_s: None,
            language: language.into(),
            model: model.into(),
            source: None,
            original_file: None,
            told_no_upload: false,
        };
        let mut md = File::create(dir.join(TRANSCRIPT_FILE))?;
        md.write_all(render_header(&front).as_bytes())?;
        md.flush()?;
        let wav = |kind: StreamKind| {
            hound::WavWriter::create(dir.join(format!("{}.wav", kind.file_stem())), wav_spec())
                .map_err(std::io::Error::other)
        };
        Ok(Recording {
            you: wav(StreamKind::You)?,
            others: wav(StreamKind::Others)?,
            dir,
            front,
            samples_since_flush: 0,
        })
    }
}

fn wav_spec() -> hound::WavSpec {
    hound::WavSpec {
        channels: 1,
        sample_rate: SAMPLE_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    }
}

fn write_samples(
    w: &mut hound::WavWriter<BufWriter<File>>,
    samples: &[f32],
) -> std::io::Result<()> {
    for &s in samples {
        let v = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        w.write_sample(v).map_err(std::io::Error::other)?;
    }
    Ok(())
}

/// A meeting being made from an imported audio file.
pub struct ImportedMeeting {
    dir: PathBuf,
    front: FrontMatter,
    audio: hound::WavWriter<BufWriter<File>>,
}

impl ImportedMeeting {
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn id(&self) -> String {
        self.dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// Append 16 kHz mono audio to `audio.wav`.
    pub fn write_audio(&mut self, samples: &[f32]) -> std::io::Result<()> {
        write_samples(&mut self.audio, samples)
    }

    pub fn set_language(&mut self, language: &str, model: &str) {
        self.front.language = language.into();
        self.front.model = model.into();
    }

    /// Close the audio file and record the duration.
    pub fn finish(self, duration_s: u64) -> std::io::Result<PathBuf> {
        self.audio.finalize().map_err(std::io::Error::other)?;
        let mut front = self.front;
        front.duration_s = Some(duration_s);
        set_front_matter(&self.dir.join(TRANSCRIPT_FILE), &front)?;
        Ok(self.dir)
    }

    /// Remove everything this import wrote: its own folder, nothing else.
    pub fn discard(self) {
        let dir = self.dir.clone();
        drop(self.audio);
        let _ = fs::remove_dir_all(dir);
    }
}

/// A meeting being recorded.
pub struct Recording {
    dir: PathBuf,
    front: FrontMatter,
    you: hound::WavWriter<BufWriter<File>>,
    others: hound::WavWriter<BufWriter<File>>,
    samples_since_flush: usize,
}

impl Recording {
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn id(&self) -> String {
        self.dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// Append 16 kHz mono audio to the stream's WAV file.
    pub fn write_audio(&mut self, stream: StreamKind, samples: &[f32]) -> std::io::Result<()> {
        let w = match stream {
            StreamKind::You => &mut self.you,
            StreamKind::Others => &mut self.others,
        };
        write_samples(w, samples)?;
        // Flushing also rewrites the WAV header, so the files stay playable after a crash.
        self.samples_since_flush += samples.len();
        if self.samples_since_flush > SAMPLE_RATE as usize * 10 {
            self.samples_since_flush = 0;
            self.you.flush().map_err(std::io::Error::other)?;
            self.others.flush().map_err(std::io::Error::other)?;
        }
        Ok(())
    }

    /// Record the language (and model) the meeting ended up using.
    pub fn set_language(&mut self, language: &str, model: &str) {
        self.front.language = language.into();
        self.front.model = model.into();
    }

    /// Append one final segment to transcript.md.
    pub fn append_segment(&self, seg: &Segment) -> std::io::Result<()> {
        append_line(&self.dir, seg)
    }

    /// Close the audio files and record the duration.
    pub fn finish(self, duration_s: u64) -> std::io::Result<PathBuf> {
        self.you.finalize().map_err(std::io::Error::other)?;
        self.others.finalize().map_err(std::io::Error::other)?;
        let mut front = self.front;
        front.duration_s = Some(duration_s);
        set_front_matter(&self.dir.join(TRANSCRIPT_FILE), &front)?;
        Ok(self.dir)
    }
}

/// Appends a final segment to a meeting's transcript. A free function so the
/// transcription thread can write without holding the recording.
pub fn append_line(dir: &Path, seg: &Segment) -> std::io::Result<()> {
    append_line_as(dir, seg, seg.stream.label())
}

/// Like `append_line`, with another speaker label (imports use "Speaker").
pub fn append_line_as(dir: &Path, seg: &Segment, label: &str) -> std::io::Result<()> {
    if !seg.is_final || seg.text.trim().is_empty() {
        return Ok(());
    }
    let mut f = OpenOptions::new()
        .append(true)
        .open(dir.join(TRANSCRIPT_FILE))?;
    writeln!(f, "{}", render_line(seg, label))?;
    Ok(())
}

pub fn format_time(ms: u64) -> String {
    let s = ms / 1000;
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

fn render_line(seg: &Segment, label: &str) -> String {
    // One line per segment; newlines inside the text would break the format.
    let text = seg.text.replace(['\n', '\r'], " ");
    format!(
        "**[{}] {}:** {}\n",
        format_time(seg.start_ms),
        label,
        text.trim()
    )
}

fn render_header(front: &FrontMatter) -> String {
    let yaml = serde_yaml::to_string(front).unwrap_or_default();
    format!("---\n{yaml}---\n\n# {}\n\n## Transcript\n\n", front.title)
}

fn split_front_matter(text: &str) -> Option<(&str, &str)> {
    let rest = text.strip_prefix("---\n")?;
    let end = rest.find("\n---\n")?;
    Some((&rest[..end + 1], &rest[end + 5..]))
}

fn set_front_matter(path: &Path, front: &FrontMatter) -> std::io::Result<()> {
    let text = fs::read_to_string(path)?;
    let body = split_front_matter(&text).map(|(_, b)| b).unwrap_or(&text);
    let yaml = serde_yaml::to_string(front).map_err(std::io::Error::other)?;
    let tmp = path.with_extension("md.tmp");
    fs::write(&tmp, format!("---\n{yaml}---\n{body}"))?;
    fs::rename(tmp, path)
}

fn read_front(dir: &Path) -> Option<FrontMatter> {
    let text = fs::read_to_string(dir.join(TRANSCRIPT_FILE)).ok()?;
    let (yaml, _) = split_front_matter(&text)?;
    serde_yaml::from_str(yaml).ok()
}

/// The meeting has ended and its transcript is complete.
pub fn is_finished(dir: &Path) -> bool {
    read_front(dir).is_some_and(|f| f.duration_s.is_some())
}

/// Bytes used by the files in a meeting folder.
pub fn disk_bytes(dir: &Path) -> u64 {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.metadata().ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum()
}

fn read_summary(dir: &Path) -> Option<MeetingSummary> {
    let front = read_front(dir)?;
    Some(MeetingSummary {
        id: dir.file_name()?.to_string_lossy().into_owned(),
        title: front.title,
        started: front.started,
        duration_s: front.duration_s,
        language: front.language,
        path: dir.to_path_buf(),
        imported_from: front
            .original_file
            .filter(|_| front.source.as_deref() == Some("imported")),
        disk_bytes: disk_bytes(dir),
        told_no_upload: front.told_no_upload,
    })
}

fn parse_lines(text: &str) -> Vec<TranscriptLine> {
    let body = split_front_matter(text).map(|(_, b)| b).unwrap_or(text);
    body.lines()
        .filter_map(|l| {
            let rest = l.strip_prefix("**[")?;
            let (time, rest) = rest.split_once("] ")?;
            let (speaker, text) = rest.split_once(":** ")?;
            Some(TranscriptLine {
                time: time.into(),
                speaker: speaker.into(),
                text: text.into(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(stream: StreamKind, start_ms: u64, text: &str) -> Segment {
        Segment {
            id: 1,
            stream,
            start_ms,
            end_ms: start_ms + 1000,
            text: text.into(),
            is_final: true,
        }
    }

    #[test]
    fn records_lists_and_reads_back() {
        let tmp = tempfile::tempdir().unwrap();
        let store = MeetingStore::new(tmp.path().join("Habibi"));
        let started = Local::now();
        let mut rec = store.create(started, "en", "parakeet").unwrap();
        rec.write_audio(StreamKind::You, &[0.0, 0.5, -0.5]).unwrap();
        rec.write_audio(StreamKind::Others, &[0.1; 1600]).unwrap();
        rec.append_segment(&seg(StreamKind::You, 3_000, "Hello there."))
            .unwrap();
        rec.append_segment(&seg(StreamKind::Others, 65_500, "Hi!\nHow are you?"))
            .unwrap();
        // Interim lines are never saved.
        let mut interim = seg(StreamKind::You, 1, "partial");
        interim.is_final = false;
        rec.append_segment(&interim).unwrap();
        let dir = rec.finish(72).unwrap();

        let md = fs::read_to_string(dir.join(TRANSCRIPT_FILE)).unwrap();
        assert!(md.contains("**[00:00:03] You:** Hello there."));
        assert!(md.contains("**[00:01:05] Others:** Hi! How are you?"));
        assert!(!md.contains("partial"));
        assert!(md.contains("duration_s: 72"));

        let list = store.list();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].duration_s, Some(72));
        assert_eq!(list[0].language, "en");
        let detail = store.read(&list[0].id).unwrap();
        assert_eq!(detail.lines.len(), 2);
        assert_eq!(detail.lines[1].speaker, "Others");

        let r = hound::WavReader::open(dir.join("others.wav")).unwrap();
        assert_eq!(r.spec().sample_rate, 16_000);
        assert_eq!(r.len(), 1600);
        assert!(store.read("../etc").is_none());
        assert!(detail.notes.is_none());

        // Notes go above the transcript; the transcript reads back unchanged.
        let notes = crate::notes::Notes {
            summary: "They said hello.".into(),
            summary_flags: vec![],
            decisions: vec![],
            action_items: vec![crate::notes::Item {
                text: "Reply".into(),
                lines: vec![1],
                times: vec!["00:01:05".into()],
                ..Default::default()
            }],
            meta: crate::notes::NotesMeta {
                engine: "Fake".into(),
                on_device: true,
                language: crate::notes::NotesLanguage::English,
                text_lang: "en".into(),
                generated: Local::now(),
            },
        };
        store.save_notes(&list[0].id, &notes).unwrap();
        store.save_notes(&list[0].id, &notes).unwrap();
        let md = fs::read_to_string(dir.join(TRANSCRIPT_FILE)).unwrap();
        assert_eq!(md.matches("## Notes").count(), 1);
        assert!(md.find("## Notes").unwrap() < md.find("## Transcript").unwrap());
        assert!(md.contains("- Reply [00:01:05]"));
        let again = store.read(&list[0].id).unwrap();
        assert_eq!(again.lines, detail.lines);
        assert_eq!(again.notes.unwrap(), notes);
        assert_eq!(store.list()[0].duration_s, Some(72));
        assert!(store.save_notes("../x", &notes).is_err());
    }

    #[test]
    fn imported_meetings_and_the_no_upload_mark() {
        let tmp = tempfile::tempdir().unwrap();
        let store = MeetingStore::new(tmp.path());
        let mut m = store
            .create_import(Local::now(), "hi", "indic", "WhatsApp Ptt 2026-12-10.opus")
            .unwrap();
        m.write_audio(&[0.1; 16_000]).unwrap();
        append_line_as(
            m.dir(),
            &seg(StreamKind::Others, 2_000, "नमस्ते"),
            IMPORT_SPEAKER,
        )
        .unwrap();
        m.set_language("hi", "indicconformer-hi");
        let dir = m.finish(1).unwrap();
        assert!(dir.join(IMPORT_AUDIO_FILE).exists());
        let list = store.list();
        assert_eq!(
            list[0].imported_from.as_deref(),
            Some("WhatsApp Ptt 2026-12-10.opus")
        );
        assert_eq!(list[0].title, "WhatsApp Ptt 2026-12-10.opus");
        assert!(list[0].disk_bytes > 32_000, "{}", list[0].disk_bytes);
        assert!(!list[0].told_no_upload);
        let d = store.read(&list[0].id).unwrap();
        assert_eq!(d.lines[0].speaker, "Speaker");
        assert_eq!(d.lines[0].text, "नमस्ते");

        // A recording is not imported; the mark round-trips and keeps the rest.
        let rec = store.create(Local::now(), "en", "m").unwrap();
        let id = rec.id();
        rec.finish(5).unwrap();
        store.mark_told_no_upload(&id).unwrap();
        let s = store.list().into_iter().find(|s| s.id == id).unwrap();
        assert!(s.told_no_upload);
        assert!(s.imported_from.is_none());
        assert_eq!(s.duration_s, Some(5));
        assert!(store.mark_told_no_upload("../x").is_err());

        // Discarding removes only the import's own folder.
        let m = store
            .create_import(Local::now(), "en", "m", "x.m4a")
            .unwrap();
        let gone = m.dir().to_path_buf();
        m.discard();
        assert!(!gone.exists());
        assert_eq!(store.list().len(), 2);
    }

    #[test]
    fn two_meetings_in_the_same_minute_get_separate_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let store = MeetingStore::new(tmp.path());
        let t = Local::now();
        let a = store.create(t, "en", "m").unwrap();
        let b = store.create(t, "en", "m").unwrap();
        assert_ne!(a.dir(), b.dir());
    }

    #[test]
    fn formats_times() {
        assert_eq!(format_time(3_723_000), "01:02:03");
    }
}
