//! The fact check run on every set of notes before they are shown or saved.
//!
//! Research (docs/research.md §7) found every local notes model inventing
//! names, dates and amounts. So each decision and action item must cite
//! transcript lines, and every name, date, number and amount in it must appear
//! in those lines:
//!
//! - an owner or due date that isn't there is **removed**, with a note saying so;
//! - anything else that isn't there is **flagged** as unverified, and the item kept;
//! - the summary is checked against the whole transcript, sentence by sentence.
//!
//! "Appears" is checked on meaning, not spelling: "12 November", "November
//! 12th" and "اتناشر نوفمبر" are the same date; "25,000", "25k" and "خمسة
//! وعشرين ألف" the same amount; "Youssef" and "يوسف" the same name (a shared
//! consonant skeleton).
//!
//! What it cannot catch: names inside Arabic or Indic free text (they are
//! checked only as owners), vague dates ("end of November"), real facts put
//! in the wrong place (a person who was in the meeting named as the wrong
//! owner), and a Latin-script name whose consonants happen to match an
//! unrelated Arabic or Indic word in the cited lines ("Abdullah" and
//! "ابعتلي", send me). Within one script, names must match exactly.

use std::collections::HashSet;

use super::lexicon::{self, NumWord};
use super::{Item, Notes};
use crate::meeting::TranscriptLine;

/// A checkable fact, in a form shared by every language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fact {
    /// A number, × 100 so "3.5" and "350" stay distinct integers.
    Num(i64),
    Month(u8),
    Weekday(u8),
    /// Days from the meeting: 0 today, 1 tomorrow, -1 yesterday.
    Day(i8),
}

/// A claim in the notes: the text it came from and the facts it may mean
/// (more than one when the word is ambiguous, as Hindi "kal" is).
#[derive(Debug, Clone)]
pub struct Claim {
    pub text: String,
    pub alternatives: Vec<Fact>,
    /// Byte range in the checked text, to report whole phrases.
    span: (usize, usize),
}

/// A word of the text, with its byte range.
#[derive(Debug, Clone)]
struct Word<'a> {
    raw: &'a str,
    norm: String,
    start: usize,
    end: usize,
    /// First word of a sentence or list item.
    sentence_start: bool,
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric()
        || ('\u{0300}'..='\u{036F}').contains(&c)
        || ('\u{0610}'..='\u{061A}').contains(&c)
        || ('\u{064B}'..='\u{065F}').contains(&c)
        || c == '\u{0670}'
        || ('\u{06D6}'..='\u{06ED}').contains(&c)
        // Indic blocks (vowel signs, virama, nukta…), except the danda marks.
        || (('\u{0900}'..='\u{0DFF}').contains(&c) && c != '\u{0964}' && c != '\u{0965}')
        || c == '\u{200C}'
        || c == '\u{200D}'
}

/// Split into words. A run of digits keeps its inner "," "." and ":" when a
/// digit follows ("25,000", "1.8", "6:00").
fn words(text: &str) -> Vec<Word<'_>> {
    let mut out = vec![];
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = 0;
    let mut sentence_start = true;
    while i < chars.len() {
        let (pos, c) = chars[i];
        if !is_word_char(c) {
            if matches!(
                c,
                '.' | '!' | '?' | '\n' | ':' | ';' | '؟' | '।' | '*' | '•'
            ) {
                sentence_start = true;
            }
            i += 1;
            continue;
        }
        let start = pos;
        let mut j = i;
        let digit = |c: char| c.is_ascii_digit() || lexicon::ascii_digit(c).is_some();
        while j < chars.len() {
            let ch = chars[j].1;
            let number_separator = matches!(ch, ',' | '.' | ':' | '٫' | '٬')
                && j > i
                && digit(chars[j - 1].1)
                && chars.get(j + 1).is_some_and(|n| digit(n.1));
            if is_word_char(ch) || number_separator {
                j += 1;
            } else {
                break;
            }
        }
        let end = chars.get(j).map_or(text.len(), |c| c.0);
        let raw = &text[start..end];
        out.push(Word {
            raw,
            norm: lexicon::normalize(raw),
            start,
            end,
            sentence_start,
        });
        sentence_start = false;
        i = j;
    }
    out
}

/// A number written with digits at the start of a word: "25,000", "1.8",
/// "30th", "6:00", "5k". Returns the value and whether it was a clock time.
fn leading_number(norm: &str) -> Option<(f64, &str)> {
    let digits_end = norm
        .char_indices()
        .find(|(_, c)| !(c.is_ascii_digit() || matches!(c, ',' | '.' | ':' | '٫' | '٬')))
        .map_or(norm.len(), |(i, _)| i);
    if digits_end == 0 || !norm.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let num = &norm[..digits_end];
    let rest = &norm[digits_end..];
    let value = if let Some((h, _m)) = num.split_once(':') {
        // A clock time: the hour is the fact ("6:00" → 6). Minutes other than
        // :00 are rare in notes and would be checked as a second number.
        h.parse::<f64>().ok()?
    } else {
        // "25,000" (thousands) vs "1,5" (decimal comma): a comma followed by
        // exactly three digits is a thousands separator.
        let cleaned: String = if num.contains(',') || num.contains('٬') {
            let parts: Vec<&str> = num.split([',', '٬']).collect();
            if parts[1..].iter().all(|p| p.len() == 3 || p.contains('.')) {
                parts.concat()
            } else {
                num.replace([',', '٬'], ".")
            }
        } else {
            num.replace('٫', ".")
        };
        cleaned.trim_end_matches('.').parse::<f64>().ok()?
    };
    Some((value, rest))
}

fn num_fact(v: f64) -> Fact {
    Fact::Num((v * 100.0).round() as i64)
}

/// Every fact in a text. `source` is true for transcript text, which also
/// reads number words that are too ambiguous to read in the notes.
fn facts(text: &str, source: bool) -> Vec<Claim> {
    let ws = words(text);
    let mut out: Vec<Claim> = vec![];
    let mut i = 0;
    while i < ws.len() {
        let w = &ws[i];
        let claim = |alts: Vec<Fact>, end: usize| Claim {
            text: text[w.start..end].to_string(),
            alternatives: alts,
            span: (w.start, end),
        };
        // Digits, with an optional multiplier word after them ("3.5 lakh").
        if let Some((mut v, rest)) = leading_number(&w.norm) {
            let mut end = w.end;
            let mut used = 1;
            let suffix = rest.trim_start_matches(['-', '.']);
            if suffix == "k" {
                v *= 1e3;
            } else if suffix == "m" || suffix == "mn" {
                v *= 1e6;
            } else if let Some(NumWord::Mult(m)) = (!suffix.is_empty())
                .then(|| lexicon::number_word(suffix, true))
                .flatten()
            {
                v *= m;
            } else if let Some(next) = ws.get(i + 1)
                && let Some(NumWord::Mult(m)) = number_word_any(&next.norm, source)
            {
                v *= m;
                end = next.end;
                used = 2;
            }
            // "5 PM" is reported as one phrase.
            if let Some(next) = ws.get(i + used)
                && matches!(next.norm.as_str(), "am" | "pm")
            {
                end = next.end;
                used += 1;
            }
            out.push(claim(vec![num_fact(v)], end));
            // A clock time's minutes, when not :00.
            if let Some((_, m)) = w.norm.split_once(':')
                && let Ok(min) = m
                    .trim_end_matches(|c: char| !c.is_ascii_digit())
                    .parse::<u32>()
                && min != 0
            {
                out.push(claim(vec![num_fact(min as f64)], end));
            }
            i += used;
            continue;
        }
        // Number words: "twenty five thousand", "خمسة وعشرين ألف".
        if number_word_any(&w.norm, source).is_some() {
            let (value, used, end) = read_number_words(&ws, i, source);
            if used > 0 {
                let alts = {
                    let mut a = vec![num_fact(value)];
                    // "الاتنين" is "the two", or Monday when the words around
                    // say it is a day ("يوم الاتنين", "الاتنين الجاي").
                    if let Some(d) = arabic_weekday(&w.norm)
                        && is_day_context(&ws, i)
                    {
                        a.push(Fact::Weekday(d));
                    }
                    a
                };
                out.push(Claim {
                    text: text[w.start..end].to_string(),
                    alternatives: alts,
                    span: (w.start, end),
                });
                i += used;
                continue;
            }
        }
        // Two-word Levantine months.
        if let Some(next) = ws.get(i + 1)
            && let Some(m) = levantine_month(&w.norm, &next.norm)
        {
            out.push(claim(vec![Fact::Month(m)], next.end));
            i += 2;
            continue;
        }
        if let Some(f) = calendar_word(w) {
            out.push(claim(f, w.end));
        }
        i += 1;
    }
    out
}

fn number_word_any(norm: &str, source: bool) -> Option<NumWord> {
    lexicon::arabic_variants(norm)
        .iter()
        .find_map(|v| lexicon::number_word(v, source))
}

fn arabic_weekday(norm: &str) -> Option<u8> {
    lexicon::arabic_variants(norm)
        .iter()
        .filter(|v| v.starts_with("ال"))
        .find_map(|v| lexicon::weekday(v))
}

/// Whether the word at `i` is named as a day: after "يوم", or before "الجاي".
fn is_day_context(ws: &[Word<'_>], i: usize) -> bool {
    let before = i
        .checked_sub(1)
        .and_then(|j| ws.get(j))
        .is_some_and(|w| lexicon::arabic_variants(&w.norm).iter().any(|v| v == "يوم"));
    let after = ws.get(i + 1).is_some_and(|w| {
        ["الجاي", "الجايه", "القادم", "الماضي", "اللي"].contains(&w.norm.as_str())
    });
    before || after
}

/// Read a run of number words from `ws[i]`. Returns (value, words used, end byte).
fn read_number_words(ws: &[Word<'_>], i: usize, source: bool) -> (f64, usize, usize) {
    let (mut total, mut current) = (0.0f64, 0.0f64);
    let mut j = i;
    let mut end = ws[i].end;
    let mut any = false;
    while j < ws.len() {
        let n = &ws[j].norm;
        // A lone "و" / "and" between number words joins them.
        if any
            && (n == "و" || n == "and")
            && ws
                .get(j + 1)
                .is_some_and(|w| number_word_any(&w.norm, source).is_some())
        {
            j += 1;
            continue;
        }
        let Some(nw) = number_word_any(n, source) else {
            break;
        };
        match nw {
            NumWord::Unit(v) => current += v,
            NumWord::Hundred => current = current.max(1.0) * 100.0,
            NumWord::Mult(m) => {
                total += current.max(1.0) * m;
                current = 0.0;
            }
        }
        any = true;
        end = ws[j].end;
        j += 1;
    }
    (total + current, if any { j - i } else { 0 }, end)
}

fn levantine_month(a: &str, b: &str) -> Option<u8> {
    let a = lexicon::arabic_variants(a);
    let first = |w: &str| a.iter().any(|v| v == w);
    let second = |ws: &[&str]| ws.contains(&b);
    if first("كانون") && second(&["الثاني", "التاني"]) {
        Some(1)
    } else if first("كانون") && second(&["الاول"]) {
        Some(12)
    } else if first("تشرين") && second(&["الثاني", "التاني"]) {
        Some(11)
    } else if first("تشرين") && second(&["الاول"]) {
        Some(10)
    } else {
        None
    }
}

/// A month, weekday or relative day.
fn calendar_word(w: &Word<'_>) -> Option<Vec<Fact>> {
    let capital = w.raw.starts_with(|c: char| c.is_uppercase());
    for v in lexicon::arabic_variants(&w.norm) {
        let v = v.trim_end_matches('.');
        if let Some(m) = lexicon::month(v)
            && (capital || !lexicon::AMBIGUOUS_EN_MONTHS.contains(&v))
        {
            return Some(vec![Fact::Month(m)]);
        }
        if let Some(d) = lexicon::weekday(v)
            && (capital || !lexicon::AMBIGUOUS_EN_WEEKDAYS.contains(&v))
        {
            return Some(vec![Fact::Weekday(d)]);
        }
        if let Some(days) = lexicon::relative_day(v) {
            return Some(days.iter().map(|d| Fact::Day(*d)).collect());
        }
    }
    None
}

/// Name-like words in the notes: capitalised Latin words inside a sentence
/// that aren't ordinary English words, months or weekdays. The first word of a
/// sentence is skipped (it is capitalised anyway, and is usually a verb:
/// "Reschedule …"). Other scripts have no capitals, so their names are only
/// checked as owners.
fn name_claims(text: &str) -> Vec<Claim> {
    let fact_spans: Vec<(usize, usize)> = facts(text, false).iter().map(|c| c.span).collect();
    words(text)
        .into_iter()
        .filter(|w| {
            let first = w.raw.chars().next().unwrap_or(' ');
            first.is_ascii_uppercase()
                && w.raw.chars().count() >= 2
                && w.raw.chars().all(|c| c.is_ascii_alphabetic())
                && !fact_spans.iter().any(|(s, e)| w.start >= *s && w.end <= *e)
                && !w.sentence_start
                && !lexicon::NOT_NAMES.contains(&w.norm.as_str())
        })
        .map(|w| Claim {
            text: w.raw.to_string(),
            alternatives: vec![],
            span: (w.start, w.end),
        })
        .collect()
}

/// What the check compares against: the facts, words and name skeletons of
/// some transcript lines.
pub struct Source {
    facts: HashSet<Fact>,
    words: HashSet<String>,
    /// (script, skeleton) of every word.
    skeletons: HashSet<(Script, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Script {
    Latin,
    Arabic,
    Devanagari,
    Tamil,
    Other,
}

fn script(word: &str) -> Script {
    match word.chars().next() {
        Some(c) if c.is_ascii_alphabetic() => Script::Latin,
        Some(c) if lexicon::is_arabic_char(c) => Script::Arabic,
        Some(c) if ('\u{0900}'..='\u{097F}').contains(&c) => Script::Devanagari,
        Some(c) if ('\u{0B80}'..='\u{0BFF}').contains(&c) => Script::Tamil,
        _ => Script::Other,
    }
}

impl Source {
    pub fn new<'a>(lines: impl IntoIterator<Item = &'a TranscriptLine>) -> Self {
        let mut s = Source {
            facts: HashSet::new(),
            words: HashSet::new(),
            skeletons: HashSet::new(),
        };
        for l in lines {
            for text in [&l.speaker, &l.text] {
                for c in facts(text, true) {
                    s.facts.extend(c.alternatives);
                }
                for w in words(text) {
                    for v in lexicon::arabic_variants(&w.norm) {
                        let sk = lexicon::skeleton(&v);
                        if sk.chars().count() >= 2 {
                            s.skeletons.insert((script(&v), sk));
                        }
                        s.words.insert(v);
                    }
                }
            }
        }
        s
    }

    fn has_fact(&self, c: &Claim) -> bool {
        c.alternatives.iter().any(|f| self.facts.contains(f))
    }

    /// Whether a name (one word) is said in the source. In the same script
    /// the spelling must match (allowing Arabic prefixes and Tamil or Hindi
    /// case endings); across scripts the consonant skeletons must match.
    fn has_name(&self, word: &str) -> bool {
        let n = lexicon::normalize(word);
        let own = script(&n);
        let variants = lexicon::arabic_variants(&n);
        if variants.iter().any(|v| self.words.contains(v)) {
            return true;
        }
        // "கார்த்திக்கிட்ட" (to Karthik), "प्रिया को".
        if matches!(own, Script::Tamil | Script::Devanagari)
            && n.chars().count() >= 3
            && self.words.iter().any(|w| w.starts_with(&n))
        {
            return true;
        }
        variants.iter().any(|v| {
            let sk = lexicon::skeleton(v);
            sk.chars().count() >= 2 && self.skeletons.iter().any(|(sc, k)| *sc != own && *k == sk)
        })
    }
}

/// Unsupported fact claims in `text`, merged into phrases ("November 15th").
fn unsupported_facts(text: &str, src: &Source) -> Vec<String> {
    let claims = facts(text, false);
    let bad: Vec<&Claim> = claims.iter().filter(|c| !src.has_fact(c)).collect();
    phrases(text, &claims, &bad)
}

/// Each bad claim reported with the fact words right next to it, so "15" in
/// "November 15th" is reported as "November 15th".
fn phrases(text: &str, all: &[Claim], bad: &[&Claim]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let near = |a: (usize, usize), b: (usize, usize)| {
        let (lo, hi) = if a.1 <= b.0 { (a.1, b.0) } else { (b.1, a.0) };
        hi >= lo
            && text[lo.min(hi)..hi.max(lo)]
                .trim_matches(|c: char| c.is_whitespace() || c == ',')
                .is_empty()
    };
    for b in bad {
        let mut span = b.span;
        for c in all {
            if c.span != b.span && (near(c.span, span)) {
                span = (span.0.min(c.span.0), span.1.max(c.span.1));
            }
        }
        let p = text[span.0..span.1].to_string();
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

fn unsupported_names(text: &str, src: &Source) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for c in name_claims(text) {
        if !src.has_name(&c.text) && !out.contains(&c.text) {
            out.push(c.text);
        }
    }
    out
}

/// Words of an owner that must each be found ("Rohit and Ananya" → two names).
fn owner_names(owner: &str) -> Vec<String> {
    words(owner)
        .into_iter()
        .map(|w| w.raw.to_string())
        .filter(|w| {
            let n = lexicon::normalize(w);
            n.chars().count() >= 2
                && !["and", "aur", "or", "the", "team", "و", "او", "और", "மற்றும்"]
                    .contains(&n.as_str())
        })
        .collect()
}

fn quote(s: &str) -> String {
    format!("“{}”", s.trim())
}

fn list(items: &[String]) -> String {
    items
        .iter()
        .map(|s| quote(s))
        .collect::<Vec<_>>()
        .join(", ")
}

/// How many of an item's owner names and facts the source doesn't support.
fn unsupported_count(item: &Item, src: &Source) -> usize {
    let mut n = 0;
    if let Some(o) = &item.owner {
        n += owner_names(o).iter().filter(|x| !src.has_name(x)).count();
    }
    if let Some(d) = &item.due {
        n += facts(d, false).iter().filter(|c| !src.has_fact(c)).count();
    }
    n + facts(&item.text, false)
        .iter()
        .filter(|c| !src.has_fact(c))
        .count()
}

/// Small models often cite the line next to the one they mean (the real
/// Qwen3.5-2B did, for "Friday" and "October 15th"). When a fact that isn't in
/// the cited lines is in a line right next to one, cite that line too, so the
/// citation points at where it was said. Nothing is accepted that isn't in
/// the transcript next to a cited line.
fn repair_citations(item: &mut Item, lines: &[TranscriptLine]) {
    let source = |ls: &[usize]| Source::new(ls.iter().map(|i| &lines[*i]));
    let mut best = unsupported_count(item, &source(&item.lines));
    if best == 0 {
        return;
    }
    let mut next: Vec<usize> = item
        .lines
        .iter()
        .flat_map(|&l| [l.wrapping_sub(1), l + 1])
        .filter(|n| *n < lines.len() && !item.lines.contains(n))
        .collect();
    next.sort_unstable();
    next.dedup();
    for n in next {
        let mut trial = item.lines.clone();
        trial.push(n);
        trial.sort_unstable();
        let c = unsupported_count(item, &source(&trial));
        if c < best {
            best = c;
            item.lines = trial;
        }
        if best == 0 {
            break;
        }
    }
}

/// Check one decision or action item against the lines it cites. Removes an
/// unsupported owner or due date and adds flags. `lines` is the whole transcript.
pub fn check_item(item: &mut Item, lines: &[TranscriptLine]) {
    check_item_with(item, lines, &Source::new(lines.iter()));
}

/// [`check_item`], with the whole transcript's [`Source`] already built.
fn check_item_with(item: &mut Item, lines: &[TranscriptLine], all: &Source) {
    item.lines.retain(|i| *i < lines.len());
    item.lines.sort_unstable();
    item.lines.dedup();
    if !item.lines.is_empty() {
        repair_citations(item, lines);
    }
    item.times = item.lines.iter().map(|i| lines[*i].time.clone()).collect();
    if item.lines.is_empty() {
        item.flags
            .push("No transcript line cited, so nothing in this item could be checked.".into());
        return;
    }
    let src = Source::new(item.lines.iter().map(|i| &lines[*i]));

    if let Some(owner) = item.owner.clone() {
        let missing: Vec<String> = owner_names(&owner)
            .into_iter()
            .filter(|n| !src.has_name(n))
            .collect();
        if !missing.is_empty() {
            item.owner = None;
            item.flags.push(format!(
                "Owner {} isn't named in the cited lines, so it was removed.",
                quote(&owner)
            ));
        }
    }
    if let Some(due) = item.due.clone() {
        let claims = facts(&due, false);
        let bad = unsupported_facts(&due, &src);
        if !bad.is_empty() {
            item.due = None;
            item.flags.push(format!(
                "Due date {} isn't in the cited lines, so it was removed.",
                quote(&due)
            ));
        } else if claims.is_empty() {
            item.flags.push(format!(
                "Due date {} has no date in it that could be checked.",
                quote(&due)
            ));
        }
    }
    let bad = unsupported_facts(&item.text, &src);
    if !bad.is_empty() {
        item.flags.push(format!(
            "Unverified: {} isn't in the cited lines.",
            list(&bad)
        ));
    }
    // Names in the text (people, places, products) are often the meeting's
    // topic, said once at the start, so they are looked for in the whole transcript.
    let names = unsupported_names(&item.text, all);
    if !names.is_empty() {
        item.flags.push(format!(
            "Unverified: {} isn't in the transcript.",
            list(&names)
        ));
    }
}

/// Split a summary into sentences.
fn sentences(text: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut start = 0;
    let b = text.as_bytes();
    for (i, c) in text.char_indices() {
        let end = i + c.len_utf8();
        let boundary = matches!(c, '.' | '!' | '?' | '؟' | '।' | '\n')
            && (end >= text.len() || b[end].is_ascii_whitespace())
            // Not the point in "1.8".
            && !(c == '.' && text[..i].ends_with(|p: char| p.is_ascii_digit()) && text[end..].starts_with(|p: char| p.is_ascii_digit()));
        if boundary {
            let s = text[start..end].trim();
            if !s.is_empty() {
                out.push(s);
            }
            start = end;
        }
    }
    let s = text[start..].trim();
    if !s.is_empty() {
        out.push(s);
    }
    out
}

/// Check the whole set of notes: every item against its cited lines, the
/// summary against the whole transcript.
pub fn check(notes: &mut Notes, lines: &[TranscriptLine]) {
    let all = Source::new(lines.iter());
    for item in notes
        .decisions
        .iter_mut()
        .chain(notes.action_items.iter_mut())
    {
        check_item_with(item, lines, &all);
    }
    notes.summary_flags.clear();
    for s in sentences(&notes.summary) {
        let mut bad = unsupported_facts(s, &all);
        bad.extend(unsupported_names(s, &all));
        if !bad.is_empty() {
            notes.summary_flags.push(format!(
                "Unverified: {} isn't in the transcript.",
                list(&bad)
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str) -> TranscriptLine {
        TranscriptLine {
            time: "00:00:01".into(),
            speaker: "Others".into(),
            text: text.into(),
        }
    }

    fn nums(text: &str, source: bool) -> Vec<Fact> {
        facts(text, source)
            .into_iter()
            .flat_map(|c| c.alternatives)
            .collect()
    }

    #[test]
    fn reads_numbers_in_every_language() {
        assert_eq!(nums("25,000 EGP", false), vec![Fact::Num(2_500_000)]);
        assert_eq!(
            nums("خمسة وعشرين ألف جنيه", true),
            vec![Fact::Num(2_500_000)]
        );
        assert_eq!(
            nums("twenty-five thousand pounds", false),
            vec![Fact::Num(2_500_000)]
        );
        assert_eq!(nums("3.5 lakh", false), vec![Fact::Num(35_000_000)]);
        assert_eq!(nums("1.8 lakh தாண்டுனா", true), vec![Fact::Num(18_000_000)]);
        assert_eq!(
            nums("٢٥ نوفمبر", false),
            vec![Fact::Num(2500), Fact::Month(11)]
        );
        assert_eq!(nums("6:00 PM", false), vec![Fact::Num(600)]);
        assert_eq!(nums("موافقين نعين الاتنين", true), vec![Fact::Num(200)]);
        assert_eq!(
            nums("يوم الاتنين", true),
            vec![Fact::Num(200), Fact::Weekday(1)]
        );
        assert_eq!(nums("6:30", false), vec![Fact::Num(600), Fact::Num(3000)]);
        assert_eq!(nums("the 30th", false), vec![Fact::Num(3000)]);
        assert_eq!(
            nums("December 15-க்குள்ள", true),
            vec![Fact::Month(12), Fact::Num(1500)]
        );
        assert_eq!(nums("night பத்து மணிக்கு", true), vec![Fact::Num(1000)]);
        assert_eq!(
            nums("اتناشر نوفمبر", true),
            vec![Fact::Num(1200), Fact::Month(11)]
        );
        assert_eq!(nums("اثنا عشر", true), vec![Fact::Num(1200)]);
        assert_eq!(nums("5k", false), vec![Fact::Num(500_000)]);
        // Ambiguous words are read in the transcript only.
        assert!(nums("do it in one go", false).is_empty());
        assert_eq!(nums("testing ke liye do din", true), vec![Fact::Num(200)]);
    }

    #[test]
    fn reads_dates_in_every_language() {
        assert_eq!(nums("قبل يوم الأحد", true), vec![Fact::Weekday(7)]);
        assert_eq!(nums("وقولي يوم الخميس", true), vec![Fact::Weekday(4)]);
        assert_eq!(nums("Thursday", false), vec![Fact::Weekday(4)]);
        assert_eq!(nums("بكرة الصبح", true), vec![Fact::Day(1)]);
        assert_eq!(nums("tomorrow morning", false), vec![Fact::Day(1)]);
        assert_eq!(
            nums("kal subah tak", true),
            vec![Fact::Day(1), Fact::Day(-1)]
        );
        assert_eq!(nums("இன்னைக்கே பண்ணிடறேன்", true), vec![Fact::Day(0)]);
        assert_eq!(nums("வெள்ளிக்கிழமை", true), vec![Fact::Weekday(5)]);
        assert_eq!(nums("تشرين الثاني", true), vec![Fact::Month(11)]);
        assert_eq!(nums("शुक्रवार तक", true), vec![Fact::Weekday(5)]);
        // "may" the verb is not May the month.
        assert!(nums("the team may decide", false).is_empty());
        assert_eq!(nums("in May", false), vec![Fact::Month(5)]);
    }

    #[test]
    fn matches_names_across_scripts() {
        let src = Source::new([
            &line("يوسف، كلم الـ agency"),
            &TranscriptLine {
                time: "00:00:02".into(),
                speaker: "[பேச்சாளர் 1 - கார்த்திக்]".into(),
                text: "சரி".into(),
            },
        ]);
        assert!(src.has_name("Youssef"));
        assert!(src.has_name("Yusuf"));
        assert!(src.has_name("يوسف"));
        assert!(src.has_name("Karthik"));
        assert!(!src.has_name("Manal"));
        assert!(!src.has_name("عبدالله"));
    }

    #[test]
    fn removes_owner_and_due_that_were_not_said_and_flags_the_rest() {
        let lines = vec![
            line("كريم، ابعتلي الـ timeline الجديد للـ launch بكرة الصبح."),
            line("أنا شايف إسبوع على الأقل. ممكن نأجل الـ launch من خمسة نوفمبر لحد اتناشر نوفمبر."),
        ];
        let mut item = Item {
            text: "Send the new launch timeline".into(),
            owner: Some("Karim".into()),
            due: Some("tomorrow morning".into()),
            lines: vec![0],
            ..Default::default()
        };
        check_item(&mut item, &lines);
        assert!(item.flags.is_empty(), "{:?}", item.flags);
        assert_eq!(item.times, vec!["00:00:01"]);

        let mut item = Item {
            text: "Send the timeline".into(),
            owner: Some("Tarek".into()),
            due: Some("Friday morning".into()),
            lines: vec![0],
            ..Default::default()
        };
        check_item(&mut item, &lines);
        assert_eq!(item.owner, None);
        assert_eq!(item.due, None);
        assert_eq!(item.flags.len(), 2);

        let mut item = Item {
            text: "Delay the launch from November 5th to November 15th".into(),
            lines: vec![1, 7],
            ..Default::default()
        };
        check_item(&mut item, &lines);
        assert_eq!(item.lines, vec![1], "the made-up line number is dropped");
        assert_eq!(item.flags.len(), 1);
        assert!(item.flags[0].contains("November 15th"), "{:?}", item.flags);
        assert!(!item.flags[0].contains("November 5th"), "{:?}", item.flags);

        let mut item = Item {
            text: "Something".into(),
            lines: vec![9],
            ..Default::default()
        };
        check_item(&mut item, &lines);
        assert!(item.flags[0].starts_with("No transcript line cited"));
    }

    #[test]
    fn a_citation_one_line_off_is_repaired_not_punished() {
        let lines = vec![
            line("Good idea. Let's do that."),
            line("Priya, have the script ready by Friday."),
            line("Sure."),
        ];
        let mut item = Item {
            text: "Prepare the shutdown script".into(),
            owner: Some("Priya".into()),
            due: Some("Friday".into()),
            lines: vec![0],
            ..Default::default()
        };
        check_item(&mut item, &lines);
        assert_eq!(item.lines, vec![0, 1]);
        assert_eq!(item.due.as_deref(), Some("Friday"));
        assert!(item.flags.is_empty(), "{:?}", item.flags);
        // Two lines away is not "next to": the due date is removed.
        let mut far = Item {
            due: Some("Friday".into()),
            lines: vec![0],
            ..item.clone()
        };
        far.lines = vec![2];
        far.owner = None;
        let lines = vec![line("Friday it is."), line("x"), line("y"), line("z")];
        check_item(&mut far, &lines);
        assert_eq!(far.due, None);
    }

    #[test]
    fn splits_summary_sentences_but_not_decimals() {
        assert_eq!(
            sentences("Bill was 2.4 lakh. Alert at 1.8 lakh!"),
            vec!["Bill was 2.4 lakh.", "Alert at 1.8 lakh!"]
        );
    }
}
