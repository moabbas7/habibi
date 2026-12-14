//! The "Let people know" message: a short, polite note the user can paste into
//! a meeting chat to say that Habibi is transcribing.
//!
//! It is only ever copied to the clipboard when the user asks. Nothing here
//! sends it anywhere.
//!
//! The default wording must never promise something the app might not keep
//! to: once cloud notes are set up (a service and a key), a meeting's
//! transcript can leave the Mac, so the default no longer says "nothing is
//! uploaded". It then says only what is always true: the transcription
//! happens on this device.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The languages the message is offered in: id, and name in that language.
pub const LANGUAGES: [(&str, &str); 3] = [("en", "English"), ("ar", "العربية"), ("hi", "हिन्दी")];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ConsentSettings {
    /// Offer the message when a recording starts.
    pub remind_on_start: bool,
    /// The language offered first: "en", "ar" or "hi".
    pub language: String,
    /// The user's own wording, per language. Absent means the default.
    pub custom: BTreeMap<String, String>,
}

impl Default for ConsentSettings {
    fn default() -> Self {
        Self {
            remind_on_start: true,
            language: "en".into(),
            custom: BTreeMap::new(),
        }
    }
}

impl ConsentSettings {
    /// Save the user's wording for a language; empty text goes back to the default.
    pub fn set_custom(&mut self, language: &str, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            self.custom.remove(language);
        } else {
            self.custom.insert(language.to_string(), text.to_string());
        }
    }
}

pub fn is_language(id: &str) -> bool {
    LANGUAGES.iter().any(|(l, _)| *l == id)
}

/// The default message. `cloud_ready`: cloud notes are set up, so the
/// message must not promise that nothing is uploaded.
pub fn default_message(language: &str, cloud_ready: bool) -> &'static str {
    match (language, cloud_ready) {
        ("ar", false) => {
            "للعلم: أستخدم تطبيق Habibi لتفريغ هذا الاجتماع نصيًا على جهازي، ولا يُرفع أي شيء. أخبروني إن كنتم تفضّلون ألا أفعل."
        }
        ("ar", true) => {
            "للعلم: أستخدم تطبيق Habibi لتفريغ هذا الاجتماع نصيًا، والتفريغ يتم على جهازي. أخبروني إن كنتم تفضّلون ألا أفعل."
        }
        ("hi", false) => {
            "बता दूँ: इस मीटिंग का ट्रांसक्रिप्ट मेरे डिवाइस पर Habibi से बन रहा है; कुछ भी अपलोड नहीं किया जाता। अगर आपको आपत्ति हो तो बता दीजिए।"
        }
        ("hi", true) => {
            "बता दूँ: इस मीटिंग का ट्रांसक्रिप्ट Habibi से बन रहा है, और यह काम मेरे डिवाइस पर ही होता है। अगर आपको आपत्ति हो तो बता दीजिए।"
        }
        (_, false) => {
            "Just so you know: I'm using Habibi to transcribe this meeting on my device. Nothing is uploaded. Let me know if you'd prefer I didn't."
        }
        (_, true) => {
            "Just so you know: I'm using Habibi to transcribe this meeting. The transcription happens on my device. Let me know if you'd prefer I didn't."
        }
    }
}

/// The message to copy, and what it tells people.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Message {
    pub language: String,
    pub text: String,
    /// The user's own wording rather than a default.
    pub custom: bool,
    /// It is the default that says nothing is uploaded. Recorded on the
    /// meeting, so a later cloud send can remind the user of it.
    pub promises_no_upload: bool,
}

pub fn message(settings: &ConsentSettings, language: &str, cloud_ready: bool) -> Message {
    let language = if is_language(language) {
        language
    } else {
        "en"
    };
    match settings.custom.get(language) {
        Some(text) => Message {
            language: language.into(),
            text: text.clone(),
            custom: true,
            promises_no_upload: false,
        },
        None => Message {
            language: language.into(),
            text: default_message(language, cloud_ready).into(),
            custom: false,
            promises_no_upload: !cloud_ready,
        },
    }
}

/// Somewhere text can be copied to. On macOS, the general pasteboard.
pub trait Clipboard {
    fn set_text(&self, text: &str) -> Result<(), String>;
}

/// Copy the message to the clipboard, and only there.
pub fn copy(
    clipboard: &dyn Clipboard,
    settings: &ConsentSettings,
    language: &str,
    cloud_ready: bool,
) -> Result<Message, String> {
    let m = message(settings, language, cloud_ready);
    clipboard.set_text(&m.text)?;
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct FakeClipboard(RefCell<Vec<String>>);
    impl Clipboard for FakeClipboard {
        fn set_text(&self, text: &str) -> Result<(), String> {
            self.0.borrow_mut().push(text.to_string());
            Ok(())
        }
    }

    /// Words that promise nothing leaves the device, in each language.
    fn promises_no_upload(text: &str) -> bool {
        let t = text.to_lowercase();
        t.contains("upload") || t.contains("يُرفع") || t.contains("يرفع") || t.contains("अपलोड")
    }

    #[test]
    fn defaults_in_three_languages() {
        for (lang, _) in LANGUAGES {
            for cloud in [false, true] {
                let m = default_message(lang, cloud);
                assert!(m.contains("Habibi"), "{lang}: {m}");
                assert!(m.chars().count() > 40, "{lang}: {m}");
            }
        }
        assert!(
            default_message("ar", false)
                .chars()
                .any(|c| ('\u{0600}'..='\u{06FF}').contains(&c))
        );
        assert!(
            default_message("hi", false)
                .chars()
                .any(|c| ('\u{0900}'..='\u{097F}').contains(&c))
        );
        // Unknown languages fall back to English.
        assert_eq!(
            message(&ConsentSettings::default(), "xx", false).language,
            "en"
        );
    }

    #[test]
    fn no_upload_promise_once_cloud_notes_are_set_up() {
        for (lang, _) in LANGUAGES {
            assert!(promises_no_upload(default_message(lang, false)), "{lang}");
            let m = message(&ConsentSettings::default(), lang, true);
            assert!(!promises_no_upload(&m.text), "{lang}: {}", m.text);
            assert!(!m.promises_no_upload);
            assert!(message(&ConsentSettings::default(), lang, false).promises_no_upload);
        }
    }

    #[test]
    fn copies_exactly_the_message_and_custom_wording() {
        let clip = FakeClipboard::default();
        let mut s = ConsentSettings::default();
        let m = copy(&clip, &s, "hi", false).unwrap();
        assert_eq!(*clip.0.borrow(), [default_message("hi", false)]);
        assert!(!m.custom);

        s.set_custom("hi", "मेरा अपना संदेश");
        let m = copy(&clip, &s, "hi", true).unwrap();
        assert_eq!(clip.0.borrow().last().unwrap(), "मेरा अपना संदेश");
        assert!(m.custom && !m.promises_no_upload);
        // Other languages keep their defaults.
        assert_eq!(message(&s, "en", false).text, default_message("en", false));

        s.set_custom("hi", "");
        assert_eq!(message(&s, "hi", false).text, default_message("hi", false));
        assert_eq!(clip.0.borrow().len(), 2, "copied only when asked");
    }
}
