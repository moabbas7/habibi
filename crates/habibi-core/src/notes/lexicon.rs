//! Words the fact check recognises: numbers, months, weekdays and relative
//! days, in the languages Habibi transcribes (English, Arabic, Hindi and
//! romanized Hindi, Tamil), plus the cross-script name skeleton.
//!
//! Arabic keys are stored normalised (see [`normalize`]).

/// How a number word combines with the words around it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NumWord {
    /// Added to the running value ("twenty" "five").
    Unit(f64),
    /// Multiplies the running value by 100 ("five hundred", "पाँच सौ").
    Hundred,
    /// Closes a group: running value × this ("thousand", "lakh", "ألف").
    Mult(f64),
}

/// Number words safe on both sides of the check.
const NUMBERS: &[(&str, NumWord)] = {
    use NumWord::*;
    &[
        // English
        ("two", Unit(2.0)),
        ("three", Unit(3.0)),
        ("four", Unit(4.0)),
        ("five", Unit(5.0)),
        ("six", Unit(6.0)),
        ("seven", Unit(7.0)),
        ("eight", Unit(8.0)),
        ("nine", Unit(9.0)),
        ("ten", Unit(10.0)),
        ("eleven", Unit(11.0)),
        ("twelve", Unit(12.0)),
        ("thirteen", Unit(13.0)),
        ("fourteen", Unit(14.0)),
        ("fifteen", Unit(15.0)),
        ("sixteen", Unit(16.0)),
        ("seventeen", Unit(17.0)),
        ("eighteen", Unit(18.0)),
        ("nineteen", Unit(19.0)),
        ("twenty", Unit(20.0)),
        ("thirty", Unit(30.0)),
        ("forty", Unit(40.0)),
        ("fifty", Unit(50.0)),
        ("sixty", Unit(60.0)),
        ("seventy", Unit(70.0)),
        ("eighty", Unit(80.0)),
        ("ninety", Unit(90.0)),
        ("hundred", Hundred),
        ("thousand", Mult(1e3)),
        ("million", Mult(1e6)),
        ("billion", Mult(1e9)),
        ("lakh", Mult(1e5)),
        ("lakhs", Mult(1e5)),
        ("lac", Mult(1e5)),
        ("crore", Mult(1e7)),
        ("crores", Mult(1e7)),
        ("hazaar", Mult(1e3)),
        ("hazar", Mult(1e3)),
        // Arabic (normalised: ة→ه, أ/إ/آ→ا, ى→ي)
        ("اتنين", Unit(2.0)),
        ("اثنين", Unit(2.0)),
        ("اثنان", Unit(2.0)),
        ("اثنتين", Unit(2.0)),
        ("اثنتان", Unit(2.0)),
        ("اثنا", Unit(2.0)),
        ("تلاته", Unit(3.0)),
        ("تلات", Unit(3.0)),
        ("ثلاثه", Unit(3.0)),
        ("ثلاث", Unit(3.0)),
        ("اربعه", Unit(4.0)),
        ("اربع", Unit(4.0)),
        ("خمسه", Unit(5.0)),
        ("خمس", Unit(5.0)),
        ("سته", Unit(6.0)),
        ("سبعه", Unit(7.0)),
        ("سبع", Unit(7.0)),
        ("تمانيه", Unit(8.0)),
        ("ثمانيه", Unit(8.0)),
        ("ثماني", Unit(8.0)),
        ("تمن", Unit(8.0)),
        ("تسعه", Unit(9.0)),
        ("تسع", Unit(9.0)),
        ("عشره", Unit(10.0)),
        ("عشر", Unit(10.0)),
        ("حداشر", Unit(11.0)),
        ("احداشر", Unit(11.0)),
        ("اتناشر", Unit(12.0)),
        ("اطناشر", Unit(12.0)),
        ("تلتاشر", Unit(13.0)),
        ("تلطاشر", Unit(13.0)),
        ("اربعتاشر", Unit(14.0)),
        ("اربعطاشر", Unit(14.0)),
        ("خمستاشر", Unit(15.0)),
        ("خمسطاشر", Unit(15.0)),
        ("ستاشر", Unit(16.0)),
        ("سطاشر", Unit(16.0)),
        ("سبعتاشر", Unit(17.0)),
        ("سبعطاشر", Unit(17.0)),
        ("تمنتاشر", Unit(18.0)),
        ("تمنطاشر", Unit(18.0)),
        ("تسعتاشر", Unit(19.0)),
        ("تسعطاشر", Unit(19.0)),
        ("عشرين", Unit(20.0)),
        ("عشرون", Unit(20.0)),
        ("تلاتين", Unit(30.0)),
        ("ثلاثين", Unit(30.0)),
        ("ثلاثون", Unit(30.0)),
        ("اربعين", Unit(40.0)),
        ("اربعون", Unit(40.0)),
        ("خمسين", Unit(50.0)),
        ("خمسون", Unit(50.0)),
        ("ستين", Unit(60.0)),
        ("ستون", Unit(60.0)),
        ("سبعين", Unit(70.0)),
        ("سبعون", Unit(70.0)),
        ("تمانين", Unit(80.0)),
        ("ثمانين", Unit(80.0)),
        ("ثمانون", Unit(80.0)),
        ("تسعين", Unit(90.0)),
        ("تسعون", Unit(90.0)),
        ("ميه", Unit(100.0)),
        ("مائه", Unit(100.0)),
        ("مئه", Unit(100.0)),
        ("ميتين", Unit(200.0)),
        ("مئتين", Unit(200.0)),
        ("مائتين", Unit(200.0)),
        ("تلتميه", Unit(300.0)),
        ("ثلاثمائه", Unit(300.0)),
        ("ربعميه", Unit(400.0)),
        ("اربعمائه", Unit(400.0)),
        ("خمسميه", Unit(500.0)),
        ("خمسمائه", Unit(500.0)),
        ("الف", Mult(1e3)),
        ("الاف", Mult(1e3)),
        ("مليون", Mult(1e6)),
        ("ملايين", Mult(1e6)),
        // Hindi (Devanagari)
        ("दो", Unit(2.0)),
        ("तीन", Unit(3.0)),
        ("चार", Unit(4.0)),
        ("पांच", Unit(5.0)),
        ("पाँच", Unit(5.0)),
        ("छह", Unit(6.0)),
        ("सात", Unit(7.0)),
        ("आठ", Unit(8.0)),
        ("नौ", Unit(9.0)),
        ("दस", Unit(10.0)),
        ("ग्यारह", Unit(11.0)),
        ("बारह", Unit(12.0)),
        ("पंद्रह", Unit(15.0)),
        ("बीस", Unit(20.0)),
        ("पच्चीस", Unit(25.0)),
        ("तीस", Unit(30.0)),
        ("चालीस", Unit(40.0)),
        ("पचास", Unit(50.0)),
        ("सौ", Hundred),
        ("हज़ार", Mult(1e3)),
        ("हजार", Mult(1e3)),
        ("लाख", Mult(1e5)),
        ("करोड़", Mult(1e7)),
        ("करोड", Mult(1e7)),
        // Tamil (stems: matched as a prefix when 4+ letters)
        ("இரண்டு", Unit(2.0)),
        ("ரெண்டு", Unit(2.0)),
        ("மூன்று", Unit(3.0)),
        ("மூணு", Unit(3.0)),
        ("நான்கு", Unit(4.0)),
        ("நாலு", Unit(4.0)),
        ("ஐந்து", Unit(5.0)),
        ("அஞ்சு", Unit(5.0)),
        ("ஏழு", Unit(7.0)),
        ("எட்டு", Unit(8.0)),
        ("ஒன்பது", Unit(9.0)),
        ("பத்து", Unit(10.0)),
        ("இருபது", Unit(20.0)),
        ("முப்பது", Unit(30.0)),
        ("நாற்பது", Unit(40.0)),
        ("ஐம்பது", Unit(50.0)),
        ("நூறு", Unit(100.0)),
        ("ஆயிரம்", Mult(1e3)),
        ("லட்சம்", Mult(1e5)),
        ("லட்ச", Mult(1e5)),
        ("கோடி", Mult(1e7)),
    ]
};

/// Number words recognised only in the transcript (the source), never in the
/// notes: they are also common words ("one", "do" = give, "ست" = lady), so
/// reading them in the notes would raise false alarms, while reading them in
/// the transcript can only make the check more lenient.
const SOURCE_ONLY_NUMBERS: &[(&str, NumWord)] = {
    use NumWord::*;
    &[
        ("one", Unit(1.0)),
        ("first", Unit(1.0)),
        ("second", Unit(2.0)),
        ("third", Unit(3.0)),
        ("fifth", Unit(5.0)),
        ("tenth", Unit(10.0)),
        ("twelfth", Unit(12.0)),
        ("fifteenth", Unit(15.0)),
        ("twentieth", Unit(20.0)),
        ("thirtieth", Unit(30.0)),
        ("واحد", Unit(1.0)),
        ("واحده", Unit(1.0)),
        ("ست", Unit(6.0)),
        ("एक", Unit(1.0)),
        ("ek", Unit(1.0)),
        ("do", Unit(2.0)),
        ("teen", Unit(3.0)),
        ("char", Unit(4.0)),
        ("chaar", Unit(4.0)),
        ("paanch", Unit(5.0)),
        ("panch", Unit(5.0)),
        ("chhe", Unit(6.0)),
        ("saat", Unit(7.0)),
        ("aath", Unit(8.0)),
        ("nau", Unit(9.0)),
        ("das", Unit(10.0)),
        ("gyarah", Unit(11.0)),
        ("barah", Unit(12.0)),
        ("pandrah", Unit(15.0)),
        ("bees", Unit(20.0)),
        ("pachees", Unit(25.0)),
        ("tees", Unit(30.0)),
        ("chalis", Unit(40.0)),
        ("pachaas", Unit(50.0)),
        ("pachas", Unit(50.0)),
        ("sau", Hundred),
        ("ஒன்று", Unit(1.0)),
        ("ஒண்ணு", Unit(1.0)),
        ("ஆறு", Unit(6.0)),
    ]
};

pub fn number_word(word: &str, source: bool) -> Option<NumWord> {
    let find = |list: &[(&str, NumWord)]| {
        list.iter()
            .find(|(k, _)| {
                *k == word || (is_tamil(k) && k.chars().count() >= 4 && word.starts_with(k))
            })
            .map(|(_, v)| *v)
    };
    find(NUMBERS).or_else(|| {
        if source {
            find(SOURCE_ONLY_NUMBERS)
        } else {
            None
        }
    })
}

/// Months: (word, 1-12). English words are matched lower-case.
const MONTHS: &[(&str, u8)] = &[
    ("january", 1),
    ("february", 2),
    ("march", 3),
    ("april", 4),
    ("may", 5),
    ("june", 6),
    ("july", 7),
    ("august", 8),
    ("september", 9),
    ("october", 10),
    ("november", 11),
    ("december", 12),
    ("jan", 1),
    ("feb", 2),
    ("mar", 3),
    ("apr", 4),
    ("jun", 6),
    ("jul", 7),
    ("aug", 8),
    ("sep", 9),
    ("sept", 9),
    ("oct", 10),
    ("nov", 11),
    ("dec", 12),
    // Arabic: Egyptian / Gulf, Maghrebi and Levantine (the two-word Levantine
    // names are handled in verify.rs).
    ("يناير", 1),
    ("فبراير", 2),
    ("مارس", 3),
    ("ابريل", 4),
    ("مايو", 5),
    ("ماي", 5),
    ("يونيو", 6),
    ("يونيه", 6),
    ("يوليو", 7),
    ("يوليه", 7),
    ("يوليوز", 7),
    ("اغسطس", 8),
    ("غشت", 8),
    ("سبتمبر", 9),
    ("شتنبر", 9),
    ("اكتوبر", 10),
    ("نوفمبر", 11),
    ("نونبر", 11),
    ("ديسمبر", 12),
    ("دجنبر", 12),
    ("شباط", 2),
    ("اذار", 3),
    ("نيسان", 4),
    ("ايار", 5),
    ("حزيران", 6),
    ("تموز", 7),
    ("ايلول", 9),
    // Hindi
    ("जनवरी", 1),
    ("फरवरी", 2),
    ("फ़रवरी", 2),
    ("मार्च", 3),
    ("अप्रैल", 4),
    ("मई", 5),
    ("जून", 6),
    ("जुलाई", 7),
    ("अगस्त", 8),
    ("सितंबर", 9),
    ("सितम्बर", 9),
    ("अक्टूबर", 10),
    ("नवंबर", 11),
    ("नवम्बर", 11),
    ("दिसंबर", 12),
    ("दिसम्बर", 12),
    // Tamil
    ("ஜனவரி", 1),
    ("பிப்ரவரி", 2),
    ("மார்ச்", 3),
    ("ஏப்ரல்", 4),
    ("ஜூன்", 6),
    ("ஜூலை", 7),
    ("ஆகஸ்ட்", 8),
    ("செப்டம்பர்", 9),
    ("அக்டோபர்", 10),
    ("நவம்பர்", 11),
    ("டிசம்பர்", 12),
];

/// English month words that are also ordinary words: only counted with a capital.
pub const AMBIGUOUS_EN_MONTHS: &[&str] =
    &["may", "march", "mar", "jan", "dec", "sept", "sep", "aug"];

pub fn month(word: &str) -> Option<u8> {
    MONTHS
        .iter()
        .find(|(k, _)| *k == word || (is_tamil(k) && word.starts_with(k)))
        .map(|(_, m)| *m)
}

/// Weekdays: (word, ISO day 1 = Monday … 7 = Sunday). Arabic ones keep "ال"
/// so "اتنين" (two) is not read as Monday.
const WEEKDAYS: &[(&str, u8)] = &[
    ("monday", 1),
    ("tuesday", 2),
    ("wednesday", 3),
    ("thursday", 4),
    ("friday", 5),
    ("saturday", 6),
    ("sunday", 7),
    ("mon", 1),
    ("tue", 2),
    ("tues", 2),
    ("wed", 3),
    ("thu", 4),
    ("thur", 4),
    ("thurs", 4),
    ("fri", 5),
    ("sat", 6),
    ("sun", 7),
    ("الاثنين", 1),
    ("الاتنين", 1),
    ("التلات", 2),
    ("الثلاثاء", 2),
    ("التلاتاء", 2),
    ("الثلاث", 2),
    ("الاربع", 3),
    ("الاربعاء", 3),
    ("الخميس", 4),
    ("الجمعه", 5),
    ("السبت", 6),
    ("الاحد", 7),
    ("الحد", 7),
    ("सोमवार", 1),
    ("मंगलवार", 2),
    ("बुधवार", 3),
    ("गुरुवार", 4),
    ("बृहस्पतिवार", 4),
    ("शुक्रवार", 5),
    ("शनिवार", 6),
    ("रविवार", 7),
    ("somvar", 1),
    ("mangalvar", 2),
    ("budhvar", 3),
    ("guruvar", 4),
    ("shukravar", 5),
    ("shanivar", 6),
    ("ravivar", 7),
    ("திங்கள்", 1),
    ("செவ்வாய்", 2),
    ("புதன்", 3),
    ("வியாழ", 4),
    ("வெள்ளி", 5),
    ("சனி", 6),
    ("ஞாயிறு", 7),
];

/// English weekday abbreviations that are also ordinary words: capital only.
pub const AMBIGUOUS_EN_WEEKDAYS: &[&str] = &["mon", "wed", "sat", "sun", "tue", "thu", "fri"];

pub fn weekday(word: &str) -> Option<u8> {
    WEEKDAYS
        .iter()
        .find(|(k, _)| *k == word || (is_tamil(k) && word.starts_with(k)))
        .map(|(_, d)| *d)
}

/// Relative days: (word, offsets it may mean). Hindi "kal" is both
/// yesterday and tomorrow.
const RELATIVE: &[(&str, &[i8])] = &[
    ("today", &[0]),
    ("tonight", &[0]),
    ("tomorrow", &[1]),
    ("yesterday", &[-1]),
    ("النهارده", &[0]),
    ("انهارده", &[0]),
    ("النهاردا", &[0]),
    ("اليوم", &[0]),
    ("بكره", &[1]),
    ("بكرا", &[1]),
    ("غدا", &[1]),
    ("الغد", &[1]),
    ("بباكر", &[1]),
    ("امبارح", &[-1]),
    ("مبارح", &[-1]),
    ("امس", &[-1]),
    ("الامس", &[-1]),
    ("आज", &[0]),
    ("कल", &[1, -1]),
    ("परसों", &[2, -2]),
    ("aaj", &[0]),
    ("kal", &[1, -1]),
    ("parson", &[2, -2]),
    ("இன்னைக்", &[0]),
    ("இன்னிக்", &[0]),
    ("இன்றைக்", &[0]),
    ("இன்று", &[0]),
    ("நாளை", &[1]),
    ("நேத்து", &[-1]),
    ("நேற்று", &[-1]),
];

pub fn relative_day(word: &str) -> Option<&'static [i8]> {
    RELATIVE
        .iter()
        .find(|(k, _)| *k == word || (is_tamil(k) && word.starts_with(k)))
        .map(|(_, d)| *d)
}

pub fn is_tamil(s: &str) -> bool {
    s.chars()
        .next()
        .is_some_and(|c| ('\u{0B80}'..='\u{0BFF}').contains(&c))
}

pub fn is_arabic_char(c: char) -> bool {
    ('\u{0600}'..='\u{06FF}').contains(&c) || ('\u{0750}'..='\u{077F}').contains(&c)
}

/// Lower-case, Arabic letter variants unified and diacritics stripped (as
/// the research's text normalisation does), digits made ASCII.
pub fn normalize(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    for c in word.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
            'ى' => 'ي',
            'ة' => 'ه',
            '\u{064B}'..='\u{0652}' | '\u{0640}' | '\u{0670}' | '\u{200C}' | '\u{200D}' => continue,
            c => ascii_digit(c).unwrap_or(c),
        };
        out.push(c);
    }
    out
}

/// Arabic-Indic, Persian, Devanagari and Tamil digits as ASCII.
pub fn ascii_digit(c: char) -> Option<char> {
    let base = match c {
        '\u{0660}'..='\u{0669}' => 0x0660,
        '\u{06F0}'..='\u{06F9}' => 0x06F0,
        '\u{0966}'..='\u{096F}' => 0x0966,
        '\u{0BE6}'..='\u{0BEF}' => 0x0BE6,
        _ => return None,
    };
    char::from_digit(c as u32 - base, 10)
}

/// The forms an Arabic word may take once a joined conjunction or preposition
/// (و ف ب ل ك) is removed, and "لل" restored to "ال". The word itself first.
pub fn arabic_variants(word: &str) -> Vec<String> {
    let mut out = vec![word.to_string()];
    if !word.chars().next().is_some_and(is_arabic_char) {
        return out;
    }
    fn add(out: &mut Vec<String>, s: String) {
        if s.chars().count() >= 2 && !out.contains(&s) {
            out.push(s);
        }
    }
    let mut cur = word.to_string();
    for _ in 0..2 {
        let mut chars = cur.chars();
        match chars.next() {
            Some('و' | 'ف' | 'ب' | 'ك') => {
                cur = chars.as_str().to_string();
                add(&mut out, cur.clone());
            }
            Some('ل') if cur.starts_with("لل") => {
                cur = format!("ال{}", &cur["لل".len()..]);
                add(&mut out, cur.clone());
            }
            Some('ل') => {
                cur = chars.as_str().to_string();
                add(&mut out, cur.clone());
            }
            _ => break,
        }
    }
    // And without the article, for numbers ("الاتنين" = the two).
    for v in out.clone() {
        if let Some(rest) = v.strip_prefix("ال") {
            add(&mut out, rest.to_string());
        }
    }
    out
}

/// A coarse consonant skeleton shared by Latin, Arabic, Devanagari and Tamil
/// spellings of a name, so "Youssef", "يوسف" and "Yusuf" all give "YSF", and
/// "Karthik" and "கார்த்திக்" give "KRTK". Vowels are dropped, voiced and
/// unvoiced pairs merged, and repeats collapsed.
pub fn skeleton(word: &str) -> String {
    let w = normalize(word);
    let chars: Vec<char> = w.chars().collect();
    let mut out: Vec<char> = vec![];
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        let initial = out.is_empty() && i == 0;
        let mut step = 1;
        let class: Option<char> = match c {
            // Latin
            's' if next == Some('h') => {
                step = 2;
                Some('S')
            }
            'c' if next == Some('h') => {
                step = 2;
                Some('S')
            }
            't' | 'd' if next == Some('h') => {
                step = 2;
                Some('T')
            }
            'k' if next == Some('h') => {
                step = 2;
                Some('H')
            }
            'g' if next == Some('h') => {
                step = 2;
                Some('K')
            }
            'p' if next == Some('h') => {
                step = 2;
                Some('F')
            }
            'c' if next == Some('k') => {
                step = 2;
                Some('K')
            }
            'b' | 'p' => Some('P'),
            't' | 'd' => Some('T'),
            'k' | 'g' | 'q' | 'c' | 'j' => Some('K'),
            's' | 'z' | 'x' => Some('S'),
            'f' => Some('F'),
            'v' | 'w' => Some('W'),
            // A final "h" after a vowel is silent ("Abdullah", "Fatimah"), as
            // a final "ه" is in Arabic.
            'h' if i + 1 == chars.len() && i > 0 && "aeiou".contains(chars[i - 1]) => None,
            'h' => Some('H'),
            'y' => initial.then_some('Y'),
            'r' => Some('R'),
            'l' => Some('L'),
            'm' => Some('M'),
            'n' => Some('N'),
            'a' | 'e' | 'i' | 'o' | 'u' => None,
            // Arabic (normalised)
            'ب' => Some('P'),
            'ت' | 'ط' | 'د' | 'ض' | 'ذ' | 'ظ' => Some('T'),
            'ث' | 'س' | 'ص' | 'ش' | 'ز' => Some('S'),
            'ج' | 'ق' | 'ك' | 'غ' => Some('K'),
            'ح' | 'خ' => Some('H'),
            'ه' => (i + 1 < chars.len()).then_some('H'),
            'ف' => Some('F'),
            'ر' => Some('R'),
            'ل' => Some('L'),
            'م' => Some('M'),
            'ن' => Some('N'),
            'و' => initial.then_some('W'),
            'ي' => initial.then_some('Y'),
            // Devanagari
            'क' | 'ख' | 'ग' | 'घ' | 'ज' | 'झ' => Some('K'),
            'च' | 'छ' | 'श' | 'ष' | 'स' => Some('S'),
            'ट' | 'ठ' | 'ड' | 'ढ' | 'त' | 'थ' | 'द' | 'ध' => Some('T'),
            'ण' | 'न' | 'ङ' | 'ञ' => Some('N'),
            'प' | 'ब' | 'भ' => Some('P'),
            'फ' => Some('F'),
            'म' => Some('M'),
            'य' => initial.then_some('Y'),
            'र' => Some('R'),
            'ल' => Some('L'),
            'व' => Some('W'),
            'ह' => Some('H'),
            // Tamil
            'க' | 'ஜ' => Some('K'),
            'ங' | 'ஞ' | 'ண' | 'ந' | 'ன' => Some('N'),
            'ச' | 'ஷ' | 'ஸ' => Some('S'),
            'ட' | 'த' => Some('T'),
            'ப' => Some('P'),
            'ம' => Some('M'),
            'ய' => initial.then_some('Y'),
            'ர' | 'ற' => Some('R'),
            'ல' | 'ழ' | 'ள' => Some('L'),
            'வ' => Some('W'),
            'ஹ' => Some('H'),
            _ => None,
        };
        if let Some(k) = class
            && out.last() != Some(&k)
        {
            out.push(k);
        }
        i += step;
    }
    out.into_iter().collect()
}

/// Capitalised words that are not names: sentence starters, note labels,
/// languages, nationalities, currency codes and the like.
pub const NOT_NAMES: &[&str] = &[
    "i",
    "a",
    "an",
    "the",
    "this",
    "that",
    "these",
    "those",
    "it",
    "its",
    "we",
    "they",
    "he",
    "she",
    "you",
    "our",
    "their",
    "his",
    "her",
    "there",
    "here",
    "if",
    "when",
    "while",
    "after",
    "before",
    "until",
    "as",
    "at",
    "by",
    "for",
    "from",
    "in",
    "into",
    "of",
    "on",
    "to",
    "with",
    "without",
    "and",
    "or",
    "but",
    "also",
    "then",
    "both",
    "all",
    "each",
    "every",
    "no",
    "not",
    "none",
    "any",
    "some",
    "one",
    "two",
    "three",
    "next",
    "last",
    "new",
    "first",
    "second",
    "final",
    "finally",
    "additionally",
    "however",
    "meanwhile",
    "overall",
    "regarding",
    "following",
    "due",
    "owner",
    "task",
    "tasks",
    "summary",
    "decision",
    "decisions",
    "action",
    "actions",
    "items",
    "item",
    "note",
    "notes",
    "meeting",
    "team",
    "everyone",
    "immediate",
    "immediately",
    "ongoing",
    "tbd",
    "n/a",
    "am",
    "pm",
    "ok",
    "okay",
    "yes",
    "phase",
    "english",
    "arabic",
    "hindi",
    "tamil",
    "kannada",
    "hinglish",
    "urdu",
    "bengali",
    "egyptian",
    "emirati",
    "saudi",
    "indian",
    "gulf",
    "levantine",
    "moroccan",
    "egp",
    "inr",
    "usd",
    "aed",
    "sar",
    "rs",
    "eur",
    "gbp",
    "you",
    "others",
    "speaker",
    "unverified",
    "is",
    "are",
    "was",
    "were",
    "will",
    "would",
    "should",
    "can",
    "could",
    "must",
    "may",
    "might",
    "has",
    "have",
    "had",
    "be",
    "been",
    "being",
    "do",
    "does",
    "did",
    "so",
    "because",
    "since",
    "although",
    "though",
    "once",
    "more",
    "most",
    "less",
    "further",
    "other",
    "another",
    "such",
    "what",
    "which",
    "who",
    "whom",
    "whose",
    "how",
    "why",
    "where",
    "about",
    "above",
    "below",
    "between",
    "during",
    "within",
    "per",
    "via",
    "up",
    "down",
    "out",
    "over",
    "under",
    "again",
    "around",
    "along",
    "across",
    "through",
    "toward",
    "towards",
    "upon",
    "among",
    "despite",
    "agreed",
    "decided",
    "discussed",
    "confirmed",
    "approved",
    "postponed",
    "deferred",
    "planned",
    "send",
    "ask",
    "call",
    "talk",
    "share",
    "prepare",
    "review",
    "update",
    "fix",
    "deploy",
    "release",
    "create",
    "set",
    "check",
    "contact",
    "follow",
    "finalize",
    "finalise",
    "draft",
    "write",
    "test",
    "hire",
    "move",
    "launch",
    "postpone",
    "defer",
    "delay",
    "increase",
    "reduce",
    "focus",
    "skip",
    "keep",
    "plan",
    "schedule",
    "confirm",
    "approve",
    "ensure",
    "provide",
    "coordinate",
    "assign",
    "handle",
    "track",
    "monitor",
    "report",
    "discuss",
    "decide",
    "deliver",
    "complete",
    "start",
    "begin",
    "finish",
    "submit",
    "design",
    "build",
    "get",
    "make",
    "take",
    "give",
    "run",
    "use",
    "add",
    "remove",
    "implement",
    "configure",
    "establish",
    "investigate",
    "resolve",
    "address",
    "proceed",
    "continue",
    "identify",
    "evaluate",
    "communicate",
    "inform",
    "notify",
    "reach",
    "arrange",
    "organize",
    "organise",
    "book",
    "buy",
    "pay",
    "approve",
    "agree",
    "allocate",
    "budget",
    "sale",
    "sales",
    "marketing",
    "support",
    "client",
    "customer",
    "customers",
    "users",
    "user",
    "app",
    "dashboard",
    "script",
    "server",
    "servers",
    "bug",
    "payment",
    "payments",
    "offers",
    "offer",
    "timeline",
    "office",
    "campaign",
    "agency",
    "developers",
    "developer",
    "candidates",
    "hiring",
    "development",
    "testing",
    "launching",
    "reports",
    "module",
    "outing",
    "creative",
    "creatives",
    "banner",
    "design",
    "gateway",
    "timeout",
    "alert",
    "cost",
    "costs",
    "bill",
    "environment",
    "test",
    "dashboard",
    "delivery",
    "plan",
    "project",
    "work",
    "job",
    "nightly",
    "daily",
    "weekly",
    "monthly",
    "morning",
    "evening",
    "afternoon",
    "night",
    "noon",
    "end",
    "week",
    "month",
    "year",
    "day",
    "days",
    "weeks",
    "months",
    "years",
    "time",
    "date",
];
