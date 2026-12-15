//! How the panel looks to who uses it: kept beside the site, in
//! `.typeset/admin/`, not in its repository.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

/// Where they are kept.
const FILE: &str = ".typeset/admin/preferences.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Preferences {
    /// None: the browser's language.
    pub(crate) lang: Option<Lang>,
    /// None: as the system is.
    pub(crate) theme: Option<Theme>,
    /// Whether single letters are shortcuts.
    pub(crate) letters: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            lang: None,
            theme: None,
            letters: true,
        }
    }
}

/// A language of the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Lang {
    Tr,
    En,
}

impl Lang {
    /// The first of the browser's languages (`Accept-Language`) the panel
    /// has.
    pub(crate) fn of_browser(accepted: &str) -> Self {
        accepted
            .split(',')
            .filter_map(|tag| tag.split([';', '-']).next())
            .find_map(|tag| match tag.trim().to_ascii_lowercase().as_str() {
                "tr" => Some(Self::Tr),
                "en" => Some(Self::En),
                _ => None,
            })
            .unwrap_or(Self::En)
    }

    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Tr => "tr",
            Self::En => "en",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Theme {
    Light,
    Dark,
}

impl Theme {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

/// The preferences of the panel of one site.
pub(crate) struct Kept {
    file: PathBuf,
    now: Mutex<Preferences>,
}

impl Kept {
    pub(crate) fn open(root: &Path) -> Self {
        let file = root.join(FILE);
        // None yet, or not readable: as at first.
        let now = fs::read(&file)
            .ok()
            .and_then(|json| serde_json::from_slice(&json).ok())
            .unwrap_or_default();
        Self {
            file,
            now: Mutex::new(now),
        }
    }

    pub(crate) fn get(&self) -> Preferences {
        *self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn set(&self, preferences: Preferences) -> std::io::Result<()> {
        *self.now.lock().unwrap_or_else(PoisonError::into_inner) = preferences;
        if let Some(folder) = self.file.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(&self.file, serde_json::to_vec(&preferences)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_browser_says_the_language() {
        let lang = |accepted| Lang::of_browser(accepted).code();
        assert_eq!(lang("tr-TR,tr;q=0.9,en;q=0.8"), "tr");
        assert_eq!(lang("de-DE, EN-us;q=0.9, tr;q=0.8"), "en");
        assert_eq!(lang("ja"), "en");
        assert_eq!(lang(""), "en");
    }

    #[test]
    fn preferences_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        let kept = Kept::open(dir.path());
        assert_eq!(kept.get(), Preferences::default());
        let dark = Preferences {
            lang: Some(Lang::Tr),
            theme: Some(Theme::Dark),
            letters: false,
        };
        kept.set(dark).unwrap();
        assert_eq!(Kept::open(dir.path()).get(), dark);
        // One that cannot be read is as good as none.
        fs::write(dir.path().join(FILE), "{").unwrap();
        assert_eq!(Kept::open(dir.path()).get(), Preferences::default());
    }
}
