//! Meeting notes, written after a recording stops.
//!
//! - [`runner`] runs the whole job: frees the speech model, checks memory,
//!   asks a [`backend`] (the local llama.cpp worker, or a cloud service the
//!   user has set up) for notes, then checks the facts ([`verify`]).
//! - This module holds what every backend shares: the prompt, the JSON the
//!   model must answer with, the checks for empty, cut-off and unreadable
//!   answers, and the Notes section of the meeting's Markdown file.
//!
//! Every decision and action item cites the transcript lines it comes from.
//! The model sees lines numbered `L1`, `L2`, … and cites those numbers; the
//! app shows and saves them as the lines' timestamps.

pub mod backend;
pub mod cloud;
pub mod lexicon;
pub mod runner;
pub mod verify;

use std::ops::Range;

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

use crate::meeting::TranscriptLine;

/// A decision or action item.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Item {
    /// The decision, or the task.
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due: Option<String>,
    /// Indexes into the meeting's transcript lines (0-based).
    pub lines: Vec<usize>,
    /// The cited lines' timestamps, as shown and saved.
    #[serde(default)]
    pub times: Vec<String>,
    /// What the fact check found: removed owners or due dates, unverified facts.
    #[serde(default)]
    pub flags: Vec<String>,
}

/// Which language the notes are written in.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NotesLanguage {
    #[default]
    English,
    /// The meeting's own language.
    Meeting,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NotesMeta {
    /// Who wrote them, e.g. "Qwen3.5-2B" or "Anthropic (claude-sonnet-5-5)".
    pub engine: String,
    pub on_device: bool,
    pub language: NotesLanguage,
    /// BCP 47 tag of the notes text, for the `lang` attribute.
    pub text_lang: String,
    pub generated: DateTime<Local>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Notes {
    pub summary: String,
    /// Sentences of the summary with facts not found in the transcript.
    #[serde(default)]
    pub summary_flags: Vec<String>,
    pub decisions: Vec<Item>,
    pub action_items: Vec<Item>,
    pub meta: NotesMeta,
}

impl Notes {
    pub fn flag_count(&self) -> usize {
        self.summary_flags.len()
            + self
                .decisions
                .iter()
                .chain(&self.action_items)
                .map(|i| i.flags.len())
                .sum::<usize>()
    }
}

/// How a model's answer ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Finish {
    /// It finished its answer.
    Stop,
    /// It hit the token limit (or the context window) first.
    Length,
    /// The service declined to answer.
    Refused,
    /// The service withheld the answer (a content filter).
    Filtered,
}

/// Why an answer can't be used. Nothing is saved in any of these cases.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum OutputError {
    #[error(
        "The notes came back empty, so nothing was saved. Try again, or try another notes model."
    )]
    Empty,
    #[error(
        "The notes were cut off before they were finished (the model reached its length limit), so nothing was saved. Try again, or try another notes model."
    )]
    CutOff,
    #[error("The service declined to write notes for this meeting, so nothing was saved.")]
    Refused,
    #[error("The service withheld its answer (content filter), so nothing was saved.")]
    Filtered,
    #[error("The notes model's answer couldn't be read ({0}), so nothing was saved. Try again.")]
    Unreadable(String),
}

pub const SYSTEM: &str =
    "You are a careful assistant that writes accurate meeting notes. Never invent facts.";

/// The language instruction for the prompt, and the `lang` tag of the result.
pub fn language_instruction(meeting_language: &str, choice: NotesLanguage) -> (String, String) {
    if choice == NotesLanguage::English {
        return ("English".into(), "en".into());
    }
    let Some(l) = crate::languages::get(meeting_language) else {
        return ("English".into(), "en".into());
    };
    let text = match l.id.as_str() {
        "en" => "English".to_string(),
        // research/notes_bench.py's phrasing for the three tested meetings.
        "hi-en" => {
            "Hinglish (Hindi mixed with English, written the way the transcript writes it)".into()
        }
        id if id.starts_with("ar") => format!(
            "{} Arabic, in Arabic script, keeping English technical words as spoken",
            l.name
                .trim_start_matches("Arabic: ")
                .trim_end_matches(" (formal)")
        ),
        _ => format!(
            "{} in its own script, keeping English words as spoken",
            l.name
        ),
    };
    (text, l.text_lang)
}

/// The user message asking for notes on `range` of the transcript.
pub fn notes_prompt(lines: &[TranscriptLine], range: Range<usize>, language: &str) -> String {
    let mut t = format!(
        "Write meeting notes for the transcript below, in {language}.\n\
         Answer with JSON only, in exactly this shape:\n\
         {{\"summary\": \"3-5 sentences\", \"decisions\": [{{\"text\": \"…\", \"lines\": [line numbers]}}], \"action_items\": [{{\"task\": \"…\", \"owner\": \"…\", \"due\": \"…\", \"lines\": [line numbers]}}]}}\n\
         Rules:\n\
         - Each transcript line starts with its number, like L12. For every decision and action item, put in \"lines\" the numbers of the lines it comes from.\n\
         - Give an owner or a due date only when the transcript says it. Otherwise use \"\".\n\
         - Use only names, dates, numbers and amounts that appear in the transcript.\n\
         - If there are no decisions or no action items, use an empty list.\n\n\
         Transcript:\n"
    );
    for i in range {
        let l = &lines[i];
        t.push_str(&format!(
            "L{} [{}] {}: {}\n",
            i + 1,
            l.time,
            l.speaker,
            l.text
        ));
    }
    t
}

/// The user message combining the summaries of a long meeting's parts.
pub fn merge_prompt(summaries: &[String], language: &str) -> String {
    let mut t = format!(
        "These are summaries of consecutive parts of one meeting. Combine them into one summary of 3-5 sentences, in {language}. Use only facts they contain.\n\
         Answer with JSON only: {{\"summary\": \"…\"}}\n\n"
    );
    for (i, s) in summaries.iter().enumerate() {
        t.push_str(&format!("Part {}: {}\n", i + 1, s));
    }
    t
}

/// Qwen3.5's chat template with thinking switched off (`enable_thinking=false`):
/// the assistant turn opens with an empty think block, so every token goes to
/// the answer. Research §7 found thinking left on used up the token limit and
/// left answers empty.
pub fn qwen_prompt(system: &str, user: &str) -> String {
    format!(
        "<|im_start|>system\n{system}<|im_end|>\n<|im_start|>user\n{user}<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n"
    )
}

/// llama.cpp grammar for the notes JSON. Every item must cite at least one
/// line. Whitespace runs are bounded so the model can't loop on them.
pub const NOTES_GRAMMAR: &str = r#"root ::= "{" ws "\"summary\"" ws ":" ws string ws "," ws "\"decisions\"" ws ":" ws decisions ws "," ws "\"action_items\"" ws ":" ws actions ws "}"
decisions ::= "[" ws ( decision ( ws "," ws decision )* )? ws "]"
decision ::= "{" ws "\"text\"" ws ":" ws string ws "," ws "\"lines\"" ws ":" ws lines ws "}"
actions ::= "[" ws ( action ( ws "," ws action )* )? ws "]"
action ::= "{" ws "\"task\"" ws ":" ws string ws "," ws "\"owner\"" ws ":" ws string ws "," ws "\"due\"" ws ":" ws string ws "," ws "\"lines\"" ws ":" ws lines ws "}"
lines ::= "[" ws int ( ws "," ws int )* ws "]"
int ::= [1-9] [0-9]{0,5}
string ::= "\"" ( [^"\\\x7F\x00-\x1F] | "\\" ( ["\\/bfnrt] | "u" [0-9a-fA-F]{4} ) )* "\""
ws ::= [ \t\n]{0,20}
"#;

pub const SUMMARY_GRAMMAR: &str = r#"root ::= "{" ws "\"summary\"" ws ":" ws string ws "}"
string ::= "\"" ( [^"\\\x7F\x00-\x1F] | "\\" ( ["\\/bfnrt] | "u" [0-9a-fA-F]{4} ) )* "\""
ws ::= [ \t\n]{0,20}
"#;

/// Notes as the model wrote them, before the fact check.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Draft {
    pub summary: String,
    pub decisions: Vec<Item>,
    pub action_items: Vec<Item>,
}

/// Owner and due-date values that mean "none".
fn blank(s: &str) -> bool {
    let t = s
        .trim()
        .trim_matches(['.', '-', '–', '—', '*', '_'])
        .trim()
        .to_lowercase();
    t.is_empty()
        || [
            "n/a",
            "na",
            "none",
            "unknown",
            "tbd",
            "not specified",
            "not mentioned",
            "unassigned",
            "not stated",
            "unspecified",
            "null",
            "غير محدد",
            "لا يوجد",
        ]
        .contains(&t.as_str())
}

fn opt(v: Option<&serde_json::Value>) -> Option<String> {
    v.and_then(|v| v.as_str())
        .filter(|s| !blank(s))
        .map(|s| s.trim().to_string())
}

/// Cited line numbers ("L12", 12 or "12") as 0-based indexes. Out-of-range
/// numbers are dropped later, by the fact check.
fn cited(v: Option<&serde_json::Value>) -> Vec<usize> {
    let Some(serde_json::Value::Array(a)) = v else {
        return vec![];
    };
    a.iter()
        .filter_map(|x| match x {
            serde_json::Value::Number(n) => n.as_u64(),
            serde_json::Value::String(s) => s.trim().trim_start_matches(['L', 'l']).parse().ok(),
            _ => None,
        })
        .filter(|n| *n >= 1)
        .map(|n| n as usize - 1)
        .collect()
}

/// The JSON object inside an answer, ignoring code fences or words around it.
fn json_object(text: &str) -> Option<&str> {
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    (end > start).then(|| &text[start..=end])
}

fn check_finish(text: &str, finish: Finish) -> Result<(), OutputError> {
    match finish {
        Finish::Refused => Err(OutputError::Refused),
        Finish::Filtered => Err(OutputError::Filtered),
        Finish::Length => Err(OutputError::CutOff),
        Finish::Stop if text.trim().is_empty() => Err(OutputError::Empty),
        Finish::Stop => Ok(()),
    }
}

/// Read a notes answer. Empty, cut-off, refused and unreadable answers are errors.
pub fn parse_output(text: &str, finish: Finish) -> Result<Draft, OutputError> {
    check_finish(text, finish)?;
    let obj =
        json_object(text).ok_or_else(|| OutputError::Unreadable("no JSON in the answer".into()))?;
    let v: serde_json::Value =
        serde_json::from_str(obj).map_err(|e| OutputError::Unreadable(e.to_string()))?;
    let summary = v
        .get("summary")
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let items = |key: &str, text_key: &str| -> Vec<Item> {
        v.get(key)
            .and_then(|a| a.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|it| {
                        let text = it
                            .get(text_key)
                            .or_else(|| it.get("text"))
                            .and_then(|t| t.as_str())?
                            .trim()
                            .to_string();
                        (!text.is_empty()).then(|| Item {
                            text,
                            owner: opt(it.get("owner")),
                            due: opt(it.get("due")),
                            lines: cited(it.get("lines")),
                            ..Default::default()
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let draft = Draft {
        summary,
        decisions: items("decisions", "text"),
        action_items: items("action_items", "task"),
    };
    if draft.summary.is_empty() && draft.decisions.is_empty() && draft.action_items.is_empty() {
        return Err(OutputError::Empty);
    }
    Ok(draft)
}

/// Read the answer to [`merge_prompt`].
pub fn parse_summary(text: &str, finish: Finish) -> Result<String, OutputError> {
    check_finish(text, finish)?;
    let obj =
        json_object(text).ok_or_else(|| OutputError::Unreadable("no JSON in the answer".into()))?;
    let v: serde_json::Value =
        serde_json::from_str(obj).map_err(|e| OutputError::Unreadable(e.to_string()))?;
    let s = v
        .get("summary")
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if s.is_empty() {
        Err(OutputError::Empty)
    } else {
        Ok(s)
    }
}

/// Split the transcript into parts whose prompt fits the model's context.
/// `budget_bytes` is a conservative stand-in for tokens (UTF-8 bytes ÷ 3
/// over-counts tokens in every script Habibi writes).
pub fn chunks(lines: &[TranscriptLine], budget_bytes: usize) -> Vec<Range<usize>> {
    let mut out = vec![];
    let mut start = 0;
    let mut size = 0;
    for (i, l) in lines.iter().enumerate() {
        let n = l.text.len() + l.speaker.len() + 20;
        if size + n > budget_bytes && i > start {
            out.push(start..i);
            start = i;
            size = 0;
        }
        size += n;
    }
    if start < lines.len() {
        out.push(start..lines.len());
    }
    out
}

// ---------------------------------------------------------------------------
// The Notes section of transcript.md

const NOTES_HEADING: &str = "## Notes\n";
const TRANSCRIPT_HEADING: &str = "## Transcript\n";
const DATA_OPEN: &str = "<!-- habibi-notes ";
const DATA_CLOSE: &str = " -->";

fn item_line(text: &str, owner: Option<&str>, due: Option<&str>, times: &[String]) -> String {
    let mut s = format!("- {}", text.replace('\n', " "));
    let mut extra = vec![];
    if let Some(o) = owner {
        extra.push(format!("Owner: {o}"));
    }
    if let Some(d) = due {
        extra.push(format!("Due: {d}"));
    }
    if !extra.is_empty() {
        s.push_str(&format!(" — {}", extra.join(" · ")));
    }
    for t in times {
        s.push_str(&format!(" [{t}]"));
    }
    s.push('\n');
    s
}

/// The Notes section, readable as Markdown, with the structure in a hidden
/// comment so the app can read it back exactly.
pub fn render_section(notes: &Notes) -> String {
    let mut s = String::from(NOTES_HEADING);
    s.push('\n');
    // "--" can't appear inside an HTML comment; outside JSON strings it never
    // occurs, and inside them "--" means the same.
    let json = serde_json::to_string(notes)
        .unwrap_or_default()
        .replace("--", "-\\u002d");
    s.push_str(&format!("{DATA_OPEN}{json}{DATA_CLOSE}\n"));
    let who = if notes.meta.on_device {
        format!("on this Mac by {}", notes.meta.engine)
    } else {
        format!("by {}, a cloud service", notes.meta.engine)
    };
    s.push_str(&format!(
        "_Written {who}, {}. Each decision and action item cites the transcript lines it comes from; names, dates, numbers and amounts not found in those lines are marked ⚠._\n\n",
        notes.meta.generated.format("%-d %b %Y, %H:%M"),
    ));
    s.push_str("### Summary\n\n");
    s.push_str(notes.summary.trim());
    s.push('\n');
    for f in &notes.summary_flags {
        s.push_str(&format!("\n> ⚠ {f}\n"));
    }
    for (heading, items) in [
        ("Decisions", &notes.decisions),
        ("Action items", &notes.action_items),
    ] {
        s.push_str(&format!("\n### {heading}\n\n"));
        if items.is_empty() {
            s.push_str("_None recorded._\n");
        }
        for it in items {
            s.push_str(&item_line(
                &it.text,
                it.owner.as_deref(),
                it.due.as_deref(),
                &it.times,
            ));
            for f in &it.flags {
                s.push_str(&format!("  - ⚠ {f}\n"));
            }
        }
    }
    s.push('\n');
    s
}

/// The notes saved in a transcript.md, if any.
pub fn read_section(md: &str) -> Option<Notes> {
    let start = md.find(&format!("\n{NOTES_HEADING}"))?;
    let rest = &md[start..];
    let end = rest
        .find(&format!("\n{TRANSCRIPT_HEADING}"))
        .unwrap_or(rest.len());
    let section = &rest[..end];
    let a = section.find(DATA_OPEN)? + DATA_OPEN.len();
    let b = a + section[a..].find(DATA_CLOSE)?;
    serde_json::from_str(&section[a..b]).ok()
}

/// `md` with its Notes section replaced by (or, the first time, given) `section`,
/// placed above the transcript.
pub fn with_section(md: &str, section: &str) -> String {
    let notes_at = md.find(&format!("\n{NOTES_HEADING}")).map(|i| i + 1);
    let transcript_at = md.find(&format!("\n{TRANSCRIPT_HEADING}")).map(|i| i + 1);
    match (notes_at, transcript_at) {
        (Some(n), Some(t)) if n < t => format!("{}{}{}", &md[..n], section, &md[t..]),
        (Some(n), None) => format!("{}{}", &md[..n], section),
        (None, Some(t)) => format!("{}{}{}", &md[..t], section, &md[t..]),
        _ => format!("{}\n{}", md.trim_end(), section),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta() -> NotesMeta {
        NotesMeta {
            engine: "Qwen3.5-2B".into(),
            on_device: true,
            language: NotesLanguage::English,
            text_lang: "en".into(),
            generated: Local::now(),
        }
    }

    #[test]
    fn reads_answers_and_rejects_bad_ones() {
        let good = r#"```json
{"summary": "We met.", "decisions": [{"text": "Ship it", "lines": [2, "L3"]}],
 "action_items": [{"task": "Write docs", "owner": "Mona", "due": "", "lines": [1]}]}
```"#;
        let d = parse_output(good, Finish::Stop).unwrap();
        assert_eq!(d.decisions[0].lines, vec![1, 2]);
        assert_eq!(d.action_items[0].owner.as_deref(), Some("Mona"));
        assert_eq!(d.action_items[0].due, None);

        assert_eq!(parse_output("", Finish::Stop), Err(OutputError::Empty));
        assert_eq!(parse_output("   \n", Finish::Stop), Err(OutputError::Empty));
        assert_eq!(
            parse_output(
                r#"{"summary": "", "decisions": [], "action_items": []}"#,
                Finish::Stop
            ),
            Err(OutputError::Empty)
        );
        // Stopped at the token limit: never used, even if it happens to parse.
        assert_eq!(
            parse_output(r#"{"summary": "We met", "decisions": ["#, Finish::Length),
            Err(OutputError::CutOff)
        );
        assert_eq!(parse_output(good, Finish::Length), Err(OutputError::CutOff));
        assert!(matches!(
            parse_output(
                r#"{"summary": "We met", "decisions": [{"text": "#,
                Finish::Stop
            ),
            Err(OutputError::Unreadable(_))
        ));
        assert!(matches!(
            parse_output("Sure! Here are the notes.", Finish::Stop),
            Err(OutputError::Unreadable(_))
        ));
        assert_eq!(
            parse_output(good, Finish::Refused),
            Err(OutputError::Refused)
        );
        assert_eq!(
            parse_summary(r#"{"summary": "All of it."}"#, Finish::Stop).unwrap(),
            "All of it."
        );
    }

    #[test]
    fn prompt_numbers_lines_and_template_turns_thinking_off() {
        let lines = vec![TranscriptLine {
            time: "00:00:05".into(),
            speaker: "You".into(),
            text: "Hello".into(),
        }];
        let p = notes_prompt(&lines, 0..1, "English");
        assert!(p.contains("L1 [00:00:05] You: Hello"));
        let q = qwen_prompt(SYSTEM, &p);
        assert!(q.ends_with("<|im_start|>assistant\n<think>\n\n</think>\n\n"));
        assert_eq!(
            language_instruction("ar-eg", NotesLanguage::Meeting).1,
            "ar"
        );
        assert!(
            language_instruction("ar-eg", NotesLanguage::Meeting)
                .0
                .starts_with("Egyptian Arabic")
        );
        assert_eq!(
            language_instruction("ar-eg", NotesLanguage::English).0,
            "English"
        );
    }

    #[test]
    fn splits_long_meetings() {
        let lines: Vec<TranscriptLine> = (0..10)
            .map(|i| TranscriptLine {
                time: format!("00:00:{i:02}"),
                speaker: "You".into(),
                text: "x".repeat(80),
            })
            .collect();
        let c = chunks(&lines, 250);
        assert_eq!(c.len(), 5);
        assert_eq!(c[0], 0..2);
        assert_eq!(c.last().unwrap().end, 10);
        assert_eq!(chunks(&lines, 100_000), vec![0..10]);
    }

    #[test]
    fn section_round_trips_and_replaces() {
        let notes = Notes {
            summary: "A -- tricky --> summary.".into(),
            summary_flags: vec![],
            decisions: vec![Item {
                text: "Postpone".into(),
                lines: vec![0],
                times: vec!["00:00:03".into()],
                ..Default::default()
            }],
            action_items: vec![Item {
                text: "Call".into(),
                owner: Some("Mona".into()),
                lines: vec![1],
                times: vec!["00:01:05".into()],
                flags: vec!["Unverified: “15” isn't in the cited lines.".into()],
                ..Default::default()
            }],
            meta: meta(),
        };
        let md = "---\ntitle: x\n---\n\n# x\n\n## Transcript\n\n**[00:00:03] You:** Hi.\n**[00:01:05] Others:** Yo.\n";
        let section = render_section(&notes);
        let data = &section[section.find(DATA_OPEN).unwrap() + DATA_OPEN.len()..];
        let data = &data[..data.find(DATA_CLOSE).unwrap()];
        assert!(!data.contains("--"), "{data}");
        let once = with_section(md, &section);
        assert!(once.find("## Notes").unwrap() < once.find("## Transcript").unwrap());
        assert!(once.contains("- Call — Owner: Mona [00:01:05]"));
        assert!(once.contains("  - ⚠ Unverified"));
        assert_eq!(read_section(&once).unwrap(), notes);
        // Regenerating replaces, never duplicates, and keeps the transcript.
        let mut again = notes.clone();
        again.summary = "Second try.".into();
        let twice = with_section(&once, &render_section(&again));
        assert_eq!(twice.matches("## Notes").count(), 1);
        assert_eq!(read_section(&twice).unwrap().summary, "Second try.");
        assert!(twice.ends_with("**[00:00:03] You:** Hi.\n**[00:01:05] Others:** Yo.\n"));
        assert!(read_section(md).is_none());
    }
}
