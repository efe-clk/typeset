//! Words of the interface in each language: `t()` in templates and the
//! month names of the `date` filter.
//!
//! - Words come from `i18n/<lang>.toml` of the site, then of the theme
//!   (`themes/<theme>/i18n/<lang>.toml`), then from typeset (Turkish and
//!   English: the words of the built-in templates and month names).
//! - Tables are flattened into dotted keys: `[nav] next = "…"` is
//!   `nav.next`. A value is a text or a list of texts.
//! - A language like `en-GB` falls back to `en`. The words of the built-in
//!   templates fall back to English, so they work in every language; any
//!   other missing word (month names included) is an error.
//! - `months.long` and `months.short` are lists of the twelve month names.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use crate::site::slash_path;

/// The folder with the words, in a site and in a theme.
pub const I18N_DIR: &str = "i18n";

/// typeset's own words.
const BUILT_IN: &[(&str, &str)] = &[
    ("en", include_str!("../i18n/en.toml")),
    ("tr", include_str!("../i18n/tr.toml")),
];

/// The language typeset's own words fall back to.
const FALLBACK: &str = "en";

/// A word: a text or a list of texts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Text {
    One(String),
    List(Vec<String>),
}

#[derive(Debug, Clone)]
struct Entry {
    text: Text,
    /// The file it comes from, for messages.
    origin: String,
}

/// The words of every language.
#[derive(Debug, Default)]
pub struct I18n {
    /// Per file language: key → word, the site's over the theme's over
    /// typeset's.
    languages: HashMap<String, BTreeMap<String, Entry>>,
    /// The keys of typeset's own words.
    built_in: Vec<String>,
}

impl I18n {
    /// Adds every word to `hasher`, the same way for the same words.
    pub(crate) fn hash_into(&self, hasher: &mut blake3::Hasher) {
        let mut languages: Vec<_> = self.languages.iter().collect();
        languages.sort_by(|a, b| a.0.cmp(b.0));
        hasher.update(format!("{languages:?}{:?}", self.built_in).as_bytes());
    }

    /// Reads typeset's words, then the themes' (`theme_dirs`: the site's
    /// theme first, then those it extends) and the site's. Reports every
    /// broken file.
    pub fn load(root: &Path, theme_dirs: &[&Path]) -> Result<Self, Vec<String>> {
        let mut i18n = Self::built_in();
        let mut errors = Vec::new();

        let mut layers: Vec<PathBuf> = theme_dirs
            .iter()
            .rev()
            .map(|dir| dir.join(I18N_DIR))
            .collect();
        layers.push(Path::new(I18N_DIR).to_owned());
        for layer in layers {
            let Ok(entries) = fs::read_dir(root.join(&layer)) else {
                continue;
            };
            let mut files: Vec<_> = entries.filter_map(Result::ok).collect();
            files.sort_by_key(fs::DirEntry::file_name);
            for file in files {
                let name = file.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') {
                    continue;
                }
                let path = slash_path(&layer.join(&name));
                let Some(lang) = name.strip_suffix(".toml") else {
                    errors.push(format!(
                        "`{path}`: only `<language>.toml` files (`en.toml`) belong in `{}/`",
                        slash_path(&layer)
                    ));
                    continue;
                };
                let text = match fs::read_to_string(file.path()) {
                    Ok(text) => text,
                    Err(err) => {
                        errors.push(format!("`{path}`: {err}"));
                        continue;
                    }
                };
                match parse(&text, &path) {
                    Ok(words) => i18n
                        .languages
                        .entry(lang.to_owned())
                        .or_default()
                        .extend(words),
                    Err(message) => errors.push(format!("`{path}`: {message}")),
                }
            }
        }
        if errors.is_empty() {
            Ok(i18n)
        } else {
            Err(errors)
        }
    }

    /// typeset's own words only.
    pub fn built_in() -> Self {
        let mut i18n = Self::default();
        for (lang, text) in BUILT_IN {
            let words = parse(text, "built into typeset").expect("the built-in words are valid");
            i18n.built_in.extend(words.keys().cloned());
            i18n.languages.insert((*lang).to_owned(), words);
        }
        i18n.built_in.sort();
        i18n.built_in.dedup();
        i18n
    }

    /// The word `key` in `lang`.
    fn get(&self, lang: &str, key: &str) -> Option<&Entry> {
        let primary = lang.split('-').next().unwrap_or(lang);
        let mut candidates = vec![lang];
        if primary != lang {
            candidates.push(primary);
        }
        if !key.starts_with("months.") && self.built_in.iter().any(|known| known == key) {
            candidates.push(FALLBACK);
        }
        candidates
            .into_iter()
            .find_map(|code| self.languages.get(code)?.get(key))
    }

    /// The words `lang` lacks, of `used` and of every word any language
    /// has, month names aside. Falling back to English counts as lacking.
    pub(crate) fn missing(&self, lang: &str, used: &BTreeSet<String>) -> Vec<String> {
        let primary = lang.split('-').next().unwrap_or(lang);
        let has = |key: &String| {
            [lang, primary].iter().any(|code| {
                self.languages
                    .get(*code)
                    .is_some_and(|w| w.contains_key(key))
            })
        };
        let keys: BTreeSet<&String> = self
            .languages
            .values()
            .flat_map(BTreeMap::keys)
            .chain(used)
            .filter(|key| !key.starts_with("months.") && !has(key))
            .collect();
        keys.into_iter().cloned().collect()
    }

    /// The text `key` in `lang`.
    pub fn text(&self, lang: &str, key: &str) -> Result<&str, String> {
        match self.get(lang, key) {
            Some(Entry {
                text: Text::One(text),
                ..
            }) => Ok(text),
            Some(Entry { origin, .. }) => {
                Err(format!("`{key}` is a list in `{origin}`, not a text"))
            }
            None => Err(missing(lang, key)),
        }
    }

    /// The list `key` in `lang`.
    pub fn list(&self, lang: &str, key: &str) -> Result<&[String], String> {
        match self.get(lang, key) {
            Some(Entry {
                text: Text::List(list),
                ..
            }) => Ok(list),
            Some(Entry { origin, .. }) => {
                Err(format!("`{key}` is a text in `{origin}`, not a list"))
            }
            None => Err(missing(lang, key)),
        }
    }
}

fn missing(lang: &str, key: &str) -> String {
    format!("there is no `{key}` in `{lang}`; add it to `{I18N_DIR}/{lang}.toml`")
}

/// The words of one file, by dotted key.
fn parse(text: &str, origin: &str) -> Result<BTreeMap<String, Entry>, String> {
    let table: toml::Table = toml::from_str(text).map_err(|err| err.message().to_owned())?;
    let mut words = BTreeMap::new();
    flatten(&table, "", origin, &mut words)?;
    for key in ["months.long", "months.short"] {
        if let Some(entry) = words.get(key)
            && !matches!(&entry.text, Text::List(names) if names.len() == 12)
        {
            return Err(format!("`{key}` must be a list of the twelve month names"));
        }
    }
    Ok(words)
}

fn flatten(
    table: &toml::Table,
    prefix: &str,
    origin: &str,
    words: &mut BTreeMap<String, Entry>,
) -> Result<(), String> {
    for (name, value) in table {
        let key = format!("{prefix}{name}");
        let text = match value {
            toml::Value::String(text) => Text::One(text.clone()),
            toml::Value::Table(table) => {
                flatten(table, &format!("{key}."), origin, words)?;
                continue;
            }
            toml::Value::Array(items) => Text::List(
                items
                    .iter()
                    .map(|item| item.as_str().map(str::to_owned))
                    .collect::<Option<_>>()
                    .ok_or_else(|| format!("`{key}`: a list may only have texts"))?,
            ),
            _ => return Err(format!("`{key}` must be a text or a list of texts")),
        };
        words.insert(
            key,
            Entry {
                text,
                origin: origin.to_owned(),
            },
        );
    }
    Ok(())
}
