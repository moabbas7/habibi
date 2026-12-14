//! The fact check against notes real models wrote in research (docs/research.md
//! §7), including the Arabic meeting where every local model invented names,
//! dates or amounts. Inventions must be removed or flagged; correct notes must
//! come through without flags.

use chrono::Local;
use habibi_core::meeting::TranscriptLine;
use habibi_core::notes::{self, Finish, Item, Notes, NotesLanguage, NotesMeta, verify};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/notes");

/// A research transcript ("[Speaker 1 - Priya]: text" per line) as saved
/// transcript lines, 10 seconds apart.
fn transcript(name: &str) -> Vec<TranscriptLine> {
    let text = std::fs::read_to_string(format!("{FIXTURES}/{name}.txt")).unwrap();
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .enumerate()
        .map(|(i, l)| {
            let (speaker, text) = l.split_once("]: ").unwrap();
            TranscriptLine {
                time: habibi_core::meeting::format_time(i as u64 * 10_000),
                speaker: speaker.trim_start_matches('[').to_string(),
                text: text.to_string(),
            }
        })
        .collect()
}

/// Every case, checked: (name, notes after the check).
fn checked() -> Vec<(String, Notes)> {
    let cases: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{FIXTURES}/cases.json")).unwrap())
            .unwrap();
    cases["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let lines = transcript(c["transcript"].as_str().unwrap());
            let draft = notes::parse_output(&c["answer"].to_string(), Finish::Stop).unwrap();
            let mut n = Notes {
                summary: draft.summary,
                summary_flags: vec![],
                decisions: draft.decisions,
                action_items: draft.action_items,
                meta: NotesMeta {
                    engine: "fixture".into(),
                    on_device: true,
                    language: NotesLanguage::English,
                    text_lang: "en".into(),
                    generated: Local::now(),
                },
            };
            verify::check(&mut n, &lines);
            (c["name"].as_str().unwrap().to_string(), n)
        })
        .collect()
}

fn case(name: &str) -> Notes {
    checked()
        .into_iter()
        .find(|(n, _)| n == name)
        .unwrap_or_else(|| panic!("no case {name}"))
        .1
}

fn items(n: &Notes) -> impl Iterator<Item = &Item> {
    n.decisions.iter().chain(&n.action_items)
}

fn all_flags(n: &Notes) -> String {
    n.summary_flags
        .iter()
        .chain(items(n).flat_map(|i| &i.flags))
        .cloned()
        .collect::<Vec<_>>()
        .join("\n")
}

fn flagged(n: &Notes, what: &str) -> bool {
    all_flags(n).contains(&format!("“{what}"))
}

#[test]
fn print_every_case() {
    // A readable record of what the check does with each case
    // (cargo test -p habibi-core --test notes_fact_check -- --nocapture).
    for (name, n) in checked() {
        println!("== {name}");
        for f in &n.summary_flags {
            println!("  summary: {f}");
        }
        for i in items(&n) {
            println!(
                "  - {} | owner {:?} | due {:?} | {:?}",
                i.text, i.owner, i.due, i.times
            );
            for f in &i.flags {
                println!("      ⚠ {f}");
            }
        }
    }
}

/// The 2B's Arabic notes made up an attendee, "عبدالله", as owner of every item.
#[test]
fn invented_arabic_attendee_is_removed() {
    let n = case("qwen3.5-2b arabic, notes in Arabic");
    assert_eq!(n.action_items.len(), 4);
    for i in &n.action_items {
        assert_eq!(i.owner, None, "{i:?}");
        assert!(
            i.flags
                .iter()
                .any(|f| f.contains("عبدالله") && f.contains("removed")),
            "{i:?}"
        );
    }
    // Its decisions say only what was said.
    for d in &n.decisions {
        assert!(d.flags.is_empty(), "{d:?}");
    }
}

#[test]
fn invented_names_and_dates_in_english_notes_are_caught() {
    let n = case("qwen3.5-2b arabic, notes in English");
    assert!(flagged(&n, "November 15th"), "{}", all_flags(&n));
    assert!(flagged(&n, "Tameer"), "{}", all_flags(&n));
    // "Friday morning" was never said: Karim was asked for it tomorrow morning.
    let timeline = &n.action_items[0];
    assert_eq!(timeline.due, None);
    // Real facts stay: Thursday, Sunday, the two developers.
    assert_eq!(n.action_items[3].due.as_deref(), Some("before Sunday"));
    assert!(
        n.action_items[1].flags.is_empty(),
        "{:?}",
        n.action_items[1].flags
    );
    assert!(
        n.decisions[2].flags.is_empty(),
        "{:?}",
        n.decisions[2].flags
    );

    let n = case("qwen3.5-4b arabic, notes in English");
    // "Manal" was not in the meeting (Mona was).
    assert_eq!(n.action_items[0].owner, None);
    assert_eq!(n.action_items[1].owner, None);
    assert!(all_flags(&n).contains("Owner “Manal”"));
    assert!(flagged(&n, "November 15th"));
    // 25,000 EGP is what was said ("خمسة وعشرين ألف جنيه"), so it is not flagged.
    assert!(!flagged(&n, "25,000"), "{}", all_flags(&n));
    assert_eq!(n.action_items[0].due.as_deref(), Some("Tomorrow morning"));
    assert_eq!(n.action_items[2].owner.as_deref(), Some("Karim"));
    assert_eq!(n.action_items[3].owner.as_deref(), Some("Salma"));
    // "Immediate" has no date to check: kept, but marked.
    assert!(
        n.action_items[2]
            .flags
            .iter()
            .any(|f| f.contains("Immediate"))
    );
}

#[test]
fn wrong_arabic_dates_in_arabic_notes_are_caught() {
    let n = case("qwen3.5-4b arabic, notes in Arabic");
    // The launch moved to the 12th, not the 20th.
    assert!(flagged(&n, "20 نوفمبر"), "{}", all_flags(&n));
    assert!(!flagged(&n, "5 نوفمبر"), "{}", all_flags(&n));
    // Karim's timeline was due tomorrow morning, not Thursday.
    assert_eq!(n.action_items[0].due, None);
    assert_eq!(n.action_items[0].owner.as_deref(), Some("كريم"));
    // Youssef's Thursday and Salma's Sunday were said.
    assert_eq!(n.action_items[1].due.as_deref(), Some("يوم الخميس"));
    assert_eq!(n.action_items[2].due.as_deref(), Some("يوم الأحد"));
    assert!(
        n.decisions[1].flags.is_empty(),
        "{:?}",
        n.decisions[1].flags
    );
}

#[test]
fn smaller_model_inventions_are_caught() {
    let n = case("qwen3-1.7b arabic, notes in English");
    assert!(flagged(&n, "November 15"));
    for i in &n.action_items {
        assert_eq!(i.due, None, "“November 10” was never said: {i:?}");
    }
    // Offers were due before Sunday; "الاتنين" in that line means "the two".
    assert!(flagged(&n, "Monday"), "{}", all_flags(&n));

    let n = case("qwen3-1.7b hinglish, notes in English");
    assert!(flagged(&n, "5 PM"), "{}", all_flags(&n));
    assert!(flagged(&n, "October 1st"), "{}", all_flags(&n));
    assert!(
        n.decisions[2].flags.is_empty(),
        "{:?}",
        n.decisions[2].flags
    );

    let n = case("qwen3.5-4b hinglish, notes in English");
    // Times of day nobody said.
    for i in &n.action_items[..3] {
        assert_eq!(i.due, None, "{i:?}");
    }
    assert_eq!(n.action_items[3].due.as_deref(), Some("October 15th"));
    assert_eq!(n.action_items[4].due.as_deref(), Some("October 17th"));
    for d in &n.decisions {
        assert!(d.flags.is_empty(), "{d:?}");
    }
    assert!(n.summary_flags.is_empty(), "{:?}", n.summary_flags);
}

/// Notes that are right must not be flagged: in English from an Arabic
/// meeting, and from a Tamil-English meeting with lakh amounts.
#[test]
fn correct_notes_get_no_flags() {
    for name in [
        "gemma4-e2b arabic, notes in English (control)",
        "qwen3.5-4b tamil, notes in English (control)",
    ] {
        let n = case(name);
        assert_eq!(all_flags(&n), "", "{name}");
        for i in &n.action_items {
            assert!(i.owner.is_some(), "{name}: {i:?}");
        }
    }
}

#[test]
fn citations_become_timestamps() {
    let n = case("qwen3.5-4b tamil, notes in English (control)");
    assert_eq!(n.decisions[0].lines, vec![1, 5]);
    assert_eq!(n.decisions[0].times, vec!["00:00:10", "00:00:50"]);
    let md = notes::render_section(&n);
    assert!(md.contains("[00:00:10] [00:00:50]"), "{md}");
}
