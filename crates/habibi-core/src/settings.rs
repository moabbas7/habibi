//! The few choices Habibi remembers between runs, in `settings.json` in the
//! app's data folder.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// How transcripts are written. Only native script exists today: no measured
/// model reliably writes romanized or mixed-script text (research §9).
pub const OUTPUT_SCRIPTS: [&str; 3] = ["native", "mixed", "romanized"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// The meeting language last chosen: a language id, or "auto".
    pub language: String,
    /// The Arabic variety last chosen, used when detection hears Arabic.
    pub last_arabic: Option<String>,
    /// Reserved for when a model can write other scripts. Always "native" for now.
    pub output_script: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "en".into(),
            last_arabic: None,
            output_script: "native".into(),
        }
    }
}

impl Settings {
    /// Read the file, or return the defaults if it is missing or unreadable.
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    /// Write atomically, so a crash never leaves half a file.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, path)
    }

    /// Remember a meeting language (and, for Arabic, the variety).
    pub fn set_language(&mut self, id: &str) {
        self.language = id.to_string();
        if id.starts_with("ar-") {
            self.last_arabic = Some(id.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_defaults() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("settings.json");
        assert_eq!(Settings::load(&path), Settings::default());
        let mut s = Settings::default();
        s.set_language("ar-eg");
        s.set_language("hi");
        s.save(&path).unwrap();
        let back = Settings::load(&path);
        assert_eq!(back.language, "hi");
        assert_eq!(back.last_arabic.as_deref(), Some("ar-eg"));
        assert_eq!(back.output_script, "native");
        std::fs::write(&path, "not json").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
    }
}
