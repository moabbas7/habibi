//! Language packs and meeting languages.
//!
//! This is the one place that says which model transcribes which language,
//! which packs exist, and how accurate each language is known to be. The
//! accuracy notes follow `docs/research.md` §4 and §9:
//!
//! - **Improving:** independent test data put the best model above ~30% word
//!   error rate (Egyptian, Emirati, Levantine and Moroccan Arabic; Kannada and
//!   Tamil natural speech; Hinglish), or the only scores come from the
//!   dialect model's own training corpus (Saudi, Iraqi, Yemeni, Sudanese), so
//!   they say little about real-world results, which are likely worse.
//! - **Not measured:** no test was run (19 of the 22 Indian languages, and
//!   Arabic dialects outside the tested ones).
//! - **Good:** everything else that was measured.

use serde::Serialize;

use crate::catalogue::{self, WHISPER_AR_DIALECTAL_ID, WHISPER_BASE_ID, WHISPER_TURBO_ID};
use crate::pipeline::PipelineConfig;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Accuracy {
    Good,
    Improving,
    NotMeasured,
}

/// Which engine runs a language's model.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EngineKind {
    /// NVIDIA Parakeet (NeMo transducer) on sherpa-onnx.
    Parakeet,
    /// IndicConformer (NeMo CTC) on sherpa-onnx.
    NemoCtc,
    /// A Whisper model on whisper.cpp, decoding in a fixed language.
    Whisper { lang: String },
}

#[derive(Debug, Clone, Serialize)]
pub struct Language {
    /// Stable id, stored in settings and in each meeting's front matter.
    pub id: String,
    /// English name, e.g. "Arabic: Egyptian".
    pub name: String,
    /// The name in the language itself.
    pub native_name: String,
    /// The pack it belongs to: "en", "indian" or "arabic".
    pub pack: String,
    pub model_id: String,
    pub engine: EngineKind,
    pub accuracy: Accuracy,
    /// The BCP 47 tag of the text the model writes, for the `lang` attribute.
    pub text_lang: String,
    /// True when the model writes a right-to-left script.
    pub rtl: bool,
}

impl Language {
    /// The key a loaded engine is known by in the `ModelSlot`. One Whisper file
    /// serves several languages (MSA and Hinglish), so the language is part of it.
    pub fn engine_key(&self) -> String {
        match &self.engine {
            EngineKind::Whisper { lang } => format!("{}@{lang}", self.model_id),
            _ => self.model_id.clone(),
        }
    }

    pub fn pipeline_config(&self) -> PipelineConfig {
        match self.engine {
            EngineKind::Whisper { .. } => PipelineConfig::for_whisper(),
            _ => PipelineConfig::default(),
        }
    }
}

/// The 22 scheduled languages: code, English name, native name, accuracy, the
/// script tag of IndicConformer's output, and whether that script is RTL.
/// Scripts follow the conversion's notes: Kashmiri and Urdu write Perso-Arabic,
/// Sindhi writes Devanagari, Manipuri Meetei Mayek and Santali Ol Chiki.
const INDIC: [(&str, &str, &str, Accuracy, &str, bool); 22] = [
    (
        "as",
        "Assamese",
        "অসমীয়া",
        Accuracy::NotMeasured,
        "as",
        false,
    ),
    ("bn", "Bengali", "বাংলা", Accuracy::NotMeasured, "bn", false),
    ("brx", "Bodo", "बड़ो", Accuracy::NotMeasured, "brx", false),
    ("doi", "Dogri", "डोगरी", Accuracy::NotMeasured, "doi", false),
    (
        "gu",
        "Gujarati",
        "ગુજરાતી",
        Accuracy::NotMeasured,
        "gu",
        false,
    ),
    ("hi", "Hindi", "हिन्दी", Accuracy::Good, "hi", false),
    ("kn", "Kannada", "ಕನ್ನಡ", Accuracy::Improving, "kn", false),
    (
        "kok",
        "Konkani",
        "कोंकणी",
        Accuracy::NotMeasured,
        "kok",
        false,
    ),
    (
        "ks",
        "Kashmiri",
        "کٲشُر",
        Accuracy::NotMeasured,
        "ks-Arab",
        true,
    ),
    (
        "mai",
        "Maithili",
        "मैथिली",
        Accuracy::NotMeasured,
        "mai",
        false,
    ),
    (
        "ml",
        "Malayalam",
        "മലയാളം",
        Accuracy::NotMeasured,
        "ml",
        false,
    ),
    (
        "mni",
        "Manipuri",
        "ꯃꯤꯇꯩꯂꯣꯟ",
        Accuracy::NotMeasured,
        "mni-Mtei",
        false,
    ),
    ("mr", "Marathi", "मराठी", Accuracy::NotMeasured, "mr", false),
    ("ne", "Nepali", "नेपाली", Accuracy::NotMeasured, "ne", false),
    ("or", "Odia", "ଓଡ଼ିଆ", Accuracy::NotMeasured, "or", false),
    ("pa", "Punjabi", "ਪੰਜਾਬੀ", Accuracy::NotMeasured, "pa", false),
    (
        "sa",
        "Sanskrit",
        "संस्कृतम्",
        Accuracy::NotMeasured,
        "sa",
        false,
    ),
    (
        "sat",
        "Santali",
        "ᱥᱟᱱᱛᱟᱲᱤ",
        Accuracy::NotMeasured,
        "sat-Olck",
        false,
    ),
    (
        "sd",
        "Sindhi",
        "सिन्धी",
        Accuracy::NotMeasured,
        "sd-Deva",
        false,
    ),
    ("ta", "Tamil", "தமிழ்", Accuracy::Improving, "ta", false),
    ("te", "Telugu", "తెలుగు", Accuracy::NotMeasured, "te", false),
    ("ur", "Urdu", "اردو", Accuracy::NotMeasured, "ur", true),
];

/// Arabic varieties on the dialect model: id, English name, native name, accuracy.
const ARABIC_DIALECTS: [(&str, &str, &str, Accuracy); 9] = [
    ("ar-eg", "Egyptian", "مصري", Accuracy::Improving),
    (
        "ar-gulf-ae",
        "Gulf (Emirati)",
        "إماراتي",
        Accuracy::Improving,
    ),
    ("ar-gulf-sa", "Gulf (Saudi)", "سعودي", Accuracy::Improving),
    ("ar-lev", "Levantine", "شامي", Accuracy::Improving),
    ("ar-iq", "Iraqi", "عراقي", Accuracy::Improving),
    ("ar-ma", "Moroccan (Maghrebi)", "مغربي", Accuracy::Improving),
    ("ar-ye", "Yemeni", "يمني", Accuracy::Improving),
    ("ar-sd", "Sudanese", "سوداني", Accuracy::Improving),
    (
        "ar-other",
        "Other or mixed dialect",
        "لهجة أخرى",
        Accuracy::NotMeasured,
    ),
];

/// The English name of an Indian language code.
pub fn indic_name(code: &str) -> &'static str {
    INDIC
        .iter()
        .find(|l| l.0 == code)
        .map(|l| l.1)
        .unwrap_or("unknown")
}

/// Every meeting language, in the order the picker shows them.
pub fn all() -> Vec<Language> {
    let mut v = vec![Language {
        id: "en".into(),
        name: "English".into(),
        native_name: "English".into(),
        pack: "en".into(),
        model_id: catalogue::PARAKEET_EN_ID.into(),
        engine: EngineKind::Parakeet,
        accuracy: Accuracy::Good,
        text_lang: "en".into(),
        rtl: false,
    }];
    for (code, name, native, accuracy, text_lang, rtl) in INDIC {
        v.push(Language {
            id: code.into(),
            name: name.into(),
            native_name: native.into(),
            pack: "indian".into(),
            model_id: catalogue::indicconformer_id(code),
            engine: EngineKind::NemoCtc,
            accuracy,
            text_lang: text_lang.into(),
            rtl,
        });
    }
    // Hinglish: stock Whisper turbo in Hindi (research §10). It writes Devanagari.
    v.push(Language {
        id: "hi-en".into(),
        name: "Hinglish (Hindi with English)".into(),
        native_name: "हिंग्लिश".into(),
        pack: "indian".into(),
        model_id: WHISPER_TURBO_ID.into(),
        engine: EngineKind::Whisper { lang: "hi".into() },
        accuracy: Accuracy::Improving,
        text_lang: "hi".into(),
        rtl: false,
    });
    // Formal Arabic: stock Whisper turbo is the most accurate measured (11.3% WER).
    v.push(Language {
        id: "ar-msa".into(),
        name: "Arabic: Modern Standard (formal)".into(),
        native_name: "العربية الفصحى".into(),
        pack: "arabic".into(),
        model_id: WHISPER_TURBO_ID.into(),
        engine: EngineKind::Whisper { lang: "ar".into() },
        accuracy: Accuracy::Good,
        text_lang: "ar".into(),
        rtl: true,
    });
    for (id, name, native, accuracy) in ARABIC_DIALECTS {
        v.push(Language {
            id: id.into(),
            name: format!("Arabic: {name}"),
            native_name: native.into(),
            pack: "arabic".into(),
            model_id: WHISPER_AR_DIALECTAL_ID.into(),
            engine: EngineKind::Whisper { lang: "ar".into() },
            accuracy,
            text_lang: "ar".into(),
            rtl: true,
        });
    }
    v
}

pub fn get(id: &str) -> Option<Language> {
    all().into_iter().find(|l| l.id == id)
}

/// The language codes automatic detection chooses between. Whisper base is
/// reliable only for these three (research §6).
pub const DETECTABLE: [&str; 3] = ["en", "ar", "hi"];

/// The id used in settings and front matter for "detect automatically".
pub const AUTO: &str = "auto";

/// Speech needed before detection runs.
pub const DETECT_AFTER_S: f32 = 4.0;

/// The meeting language to use for a detected code.
///
/// Arabic goes to the Arabic variety used last if it is installed, then MSA,
/// then the dialect model. Returns None when nothing installed fits.
pub fn detected_language(
    code: &str,
    is_installed: impl Fn(&str) -> bool,
    last_arabic: Option<&str>,
) -> Option<String> {
    let usable = |id: &str| get(id).is_some_and(|l| is_installed(&l.model_id));
    let candidates: Vec<&str> = match code {
        "en" => vec!["en"],
        "hi" => vec!["hi", "hi-en"],
        "ar" => last_arabic
            .into_iter()
            .chain(["ar-msa", "ar-other"])
            .collect(),
        _ => vec![],
    };
    candidates
        .into_iter()
        .find(|id| usable(id))
        .map(str::to_string)
}

/// The meeting language for a target: a chosen id as it is, a detected code
/// through [`detected_language`].
pub fn resolve_target(
    target: &crate::pipeline::Target,
    is_installed: impl Fn(&str) -> bool,
    last_arabic: Option<&str>,
) -> Option<Language> {
    use crate::pipeline::Target;
    let id = match target {
        Target::Chosen(id) => id.clone(),
        Target::Detected(code) => detected_language(code, is_installed, last_arabic)?,
    };
    get(&id)
}

/// The detectable codes that have an installed model, for restricting detection.
pub fn detectable_installed(is_installed: impl Fn(&str) -> bool + Copy) -> Vec<&'static str> {
    DETECTABLE
        .into_iter()
        .filter(|code| detected_language(code, is_installed, None).is_some())
        .collect()
}

/// A model inside a pack, as the model manager lists it.
#[derive(Debug, Clone, Serialize)]
pub struct Component {
    pub model_id: String,
    /// What it is for, e.g. "Hindi" or "Dialects".
    pub label: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Pack {
    pub id: String,
    pub name: String,
    pub description: String,
    /// True when components are chosen one by one (the Indian pack).
    pub pick_components: bool,
    pub components: Vec<Component>,
}

/// The language packs, plus the optional language-detection download.
/// Silero VAD is not listed: it comes with whatever is downloaded first.
pub fn packs() -> Vec<Pack> {
    let c = |model_id: &str, label: &str| Component {
        model_id: model_id.into(),
        label: label.into(),
    };
    let mut indian: Vec<Component> = INDIC
        .iter()
        .map(|l| {
            c(
                &catalogue::indicconformer_id(l.0),
                &format!("{} · {}", l.1, l.2),
            )
        })
        .collect();
    indian.push(c(WHISPER_TURBO_ID, "Hinglish (Hindi with English)"));
    vec![
        Pack {
            id: "en".into(),
            name: "English".into(),
            description: "English meetings.".into(),
            pick_components: false,
            components: vec![c(catalogue::PARAKEET_EN_ID, "English")],
        },
        Pack {
            id: "indian".into(),
            name: "Indian languages".into(),
            description: "All 22 scheduled languages of India, one download each, and Hinglish. Choose the ones you need.".into(),
            pick_components: true,
            components: indian,
        },
        Pack {
            id: "arabic".into(),
            name: "Arabic".into(),
            description: "Arabic dialects, and formal Modern Standard Arabic.".into(),
            pick_components: true,
            components: vec![
                c(WHISPER_AR_DIALECTAL_ID, "Dialects (Egyptian, Gulf, Levantine, Iraqi, Maghrebi, Yemeni, Sudanese)"),
                c(WHISPER_TURBO_ID, "Modern Standard Arabic (formal)"),
            ],
        },
        Pack {
            id: "detect".into(),
            name: "Automatic language detection".into(),
            description: "Tells English, Arabic and Hindi apart at the start of a meeting. Optional: you can always choose the language yourself.".into(),
            pick_components: false,
            components: vec![c(WHISPER_BASE_ID, "English, Arabic or Hindi")],
        },
        Pack {
            id: "notes".into(),
            name: "Meeting notes".into(),
            description: "Writes a summary, decisions and action items on this Mac after a recording stops. Optional.".into(),
            pick_components: true,
            components: vec![
                c(catalogue::QWEN_2B_ID, "Notes (recommended): needs about 1.9 GB of free memory"),
                c(catalogue::QWEN_4B_ID, "Better notes: slower, needs about 3.3 GB of free memory"),
            ],
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_a_catalogue_model() {
        let ids: Vec<String> = catalogue::all().into_iter().map(|m| m.id).collect();
        for l in all() {
            assert!(ids.contains(&l.model_id), "{} -> {}", l.id, l.model_id);
        }
    }

    #[test]
    fn language_ids_are_unique() {
        let mut ids: Vec<String> = all().into_iter().map(|l| l.id).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n);
        assert_eq!(n, 1 + 22 + 1 + 1 + 9);
    }

    #[test]
    fn each_indian_language_has_its_own_model() {
        for (code, ..) in INDIC {
            let l = get(code).unwrap();
            assert_eq!(l.model_id, catalogue::indicconformer_id(code));
            assert_eq!(l.engine, EngineKind::NemoCtc);
        }
        assert!(get("ur").unwrap().rtl);
        assert!(get("ks").unwrap().rtl);
        assert!(!get("sd").unwrap().rtl); // writes Devanagari
    }

    #[test]
    fn arabic_and_hinglish_use_the_research_models() {
        assert_eq!(get("ar-msa").unwrap().model_id, WHISPER_TURBO_ID);
        assert_eq!(get("hi-en").unwrap().model_id, WHISPER_TURBO_ID);
        for (id, ..) in ARABIC_DIALECTS {
            let l = get(id).unwrap();
            assert_eq!(l.model_id, WHISPER_AR_DIALECTAL_ID);
            assert!(l.rtl);
        }
        // One file, two languages: they must not share a loaded engine.
        assert_ne!(
            get("ar-msa").unwrap().engine_key(),
            get("hi-en").unwrap().engine_key()
        );
    }

    #[test]
    fn weak_languages_are_flagged() {
        for id in [
            "ar-eg",
            "ar-gulf-ae",
            "ar-gulf-sa",
            "ar-lev",
            "ar-iq",
            "ar-ma",
            "ar-ye",
            "ar-sd",
            "kn",
            "ta",
            "hi-en",
        ] {
            assert_eq!(get(id).unwrap().accuracy, Accuracy::Improving, "{id}");
        }
        for id in ["en", "hi", "ar-msa"] {
            assert_eq!(get(id).unwrap().accuracy, Accuracy::Good, "{id}");
        }
        assert_eq!(get("bn").unwrap().accuracy, Accuracy::NotMeasured);
    }

    #[test]
    fn packs_hold_their_models() {
        let packs = packs();
        let models = |id: &str| -> Vec<String> {
            packs
                .iter()
                .find(|p| p.id == id)
                .unwrap()
                .components
                .iter()
                .map(|c| c.model_id.clone())
                .collect()
        };
        assert_eq!(models("en"), vec![catalogue::PARAKEET_EN_ID]);
        assert_eq!(models("indian").len(), 23);
        assert!(models("indian").contains(&WHISPER_TURBO_ID.to_string()));
        assert_eq!(
            models("arabic"),
            vec![WHISPER_AR_DIALECTAL_ID, WHISPER_TURBO_ID]
        );
        // Every language's model is downloadable from some pack.
        let all_models: Vec<String> = packs
            .iter()
            .flat_map(|p| p.components.iter().map(|c| c.model_id.clone()))
            .collect();
        for l in all() {
            assert!(all_models.contains(&l.model_id), "{}", l.id);
        }
    }

    #[test]
    fn detection_picks_an_installed_language() {
        let only = |ids: &'static [&'static str]| move |m: &str| ids.contains(&m);
        let dialect_only = only(&[WHISPER_AR_DIALECTAL_ID]);
        assert_eq!(
            detected_language("ar", dialect_only, None).as_deref(),
            Some("ar-other")
        );
        assert_eq!(
            detected_language("ar", dialect_only, Some("ar-eg")).as_deref(),
            Some("ar-eg")
        );
        let turbo = only(&[WHISPER_TURBO_ID]);
        assert_eq!(
            detected_language("ar", turbo, Some("ar-eg")).as_deref(),
            Some("ar-msa")
        );
        assert_eq!(
            detected_language("hi", turbo, None).as_deref(),
            Some("hi-en")
        );
        assert_eq!(detected_language("en", turbo, None), None);
        let en = only(&[catalogue::PARAKEET_EN_ID]);
        assert_eq!(detectable_installed(en), vec!["en"]);
    }
}
