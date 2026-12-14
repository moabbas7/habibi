//! The clipboard, for the "Let people know" message. Text is put there only
//! when the user presses a Copy button.

use habibi_core::consent::Clipboard;

#[cfg(target_os = "macos")]
pub use mac::Pasteboard;

#[cfg(target_os = "macos")]
mod mac {
    use super::Clipboard;
    use cidre::{arc, ns};

    /// An AppKit pasteboard: the general one (what ⌘V pastes), or a private
    /// one for tests.
    pub struct Pasteboard {
        pb: arc::R<ns::Pasteboard>,
        private: bool,
    }

    impl Pasteboard {
        pub fn general() -> Self {
            Self {
                pb: ns::Pasteboard::general(),
                private: false,
            }
        }

        /// A new pasteboard of its own, so tests never touch the user's clipboard.
        #[cfg(test)]
        pub fn private() -> Self {
            Self {
                pb: ns::Pasteboard::with_unique_name(),
                private: true,
            }
        }

        #[cfg(test)]
        pub fn text(&self) -> Option<String> {
            self.pb
                .string_for_type(ns::pasteboard_types::string())
                .map(|s| s.to_string())
        }
    }

    impl Drop for Pasteboard {
        fn drop(&mut self) {
            if self.private {
                self.pb.release_globally();
            }
        }
    }

    impl Clipboard for Pasteboard {
        fn set_text(&self, text: &str) -> Result<(), String> {
            let mut pb = self.pb.retained();
            pb.clear_contents();
            let s = ns::String::with_str(text);
            if pb.set_string_for_type(&s, ns::pasteboard_types::string()) {
                Ok(())
            } else {
                Err("The message couldn't be copied to the clipboard.".into())
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub struct Pasteboard;

#[cfg(not(target_os = "macos"))]
impl Pasteboard {
    pub fn general() -> Self {
        Self
    }
}

#[cfg(not(target_os = "macos"))]
impl Clipboard for Pasteboard {
    fn set_text(&self, _text: &str) -> Result<(), String> {
        Err("Copying isn't available on this platform yet.".into())
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use habibi_core::consent::{self, ConsentSettings};

    #[test]
    fn copies_arabic_and_hindi_to_a_private_pasteboard() {
        let pb = Pasteboard::private();
        let mut settings = ConsentSettings::default();
        for lang in ["ar", "hi", "en"] {
            let m = consent::copy(&pb, &settings, lang, false).unwrap();
            assert_eq!(pb.text().as_deref(), Some(m.text.as_str()), "{lang}");
            assert_eq!(m.text, consent::default_message(lang, false));
        }
        settings.set_custom("ar", "سأفرّغ الاجتماع على جهازي، هل تمانعون؟");
        consent::copy(&pb, &settings, "ar", true).unwrap();
        assert_eq!(
            pb.text().as_deref(),
            Some("سأفرّغ الاجتماع على جهازي، هل تمانعون؟")
        );
    }
}
