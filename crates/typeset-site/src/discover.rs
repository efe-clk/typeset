//! Finding the pages of a site in `content/`.
//!
//! - Every `.typ` file is a page; `index.typ` is the page of its folder.
//! - Names starting with `_` (helpers such as `_lib.typ`, `_partials/`) and
//!   `.` (hidden) are skipped. `_collection.toml` marks a collection folder,
//!   `_from_data.toml` one whose pages are made from data ([`crate::from_data`]).
//! - Other files are not pages; they are published when a page uses them.
//! - On a site with several languages, a page's language comes from a
//!   top-level language folder (`content/en/...`) or a file name suffix
//!   (`about.en.typ`); otherwise it is the default language.
//! - Folder and file names become URL segments with [`typeset_html::slug`].
//!
//! Folders are read in name order, so the result is the same on every
//! machine.

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::config::Config;
use crate::from_data::Item;

/// The folder with the pages.
pub const CONTENT_DIR: &str = "content";

/// The file that makes a folder a collection.
pub const COLLECTION_FILE: &str = "_collection.toml";

/// The file that makes pages in a folder from data.
pub const FROM_DATA_FILE: &str = "_from_data.toml";

/// A page source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// The file, relative to the site root: `content/news/first.typ`. Each
    /// page has its own; that of a page made from data does not exist.
    pub path: PathBuf,
    /// The page's language.
    pub lang: String,
    /// URL segments of the folders below `content/` (and below the language
    /// folder): `["news"]`.
    pub dirs: Vec<String>,
    /// URL segment of the file; `None` for `index.typ`.
    pub name: Option<String>,
    /// What the page is made from, if it is made from data.
    pub item: Option<Arc<Item>>,
}

impl Source {
    /// The Typst file of the page.
    pub fn file(&self) -> &Path {
        self.item.as_ref().map_or(&self.path, |item| &item.template)
    }
}

/// Everything found in `content/`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Content {
    /// Pages, in path order.
    pub pages: Vec<Source>,
    /// Folders with a `_collection.toml`, in path order.
    pub collections: Vec<MarkedDir>,
    /// Folders with a `_from_data.toml`, in path order.
    pub from_data: Vec<MarkedDir>,
}

/// A folder with a `_collection.toml` or a `_from_data.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkedDir {
    /// The folder, relative to the site root: `content/news`.
    pub path: PathBuf,
    /// URL segments of the folder below `content/` and below the language
    /// folder, like [`Source::dirs`]: `["news"]`.
    pub dirs: Vec<String>,
    /// The language, if the folder is inside a language folder; then the
    /// settings apply to that language only.
    pub lang: Option<String>,
}

/// A problem with a file or folder in `content/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoverError {
    /// The file or folder, relative to the site root.
    pub path: PathBuf,
    /// Line and column (1-based) in a file, if known.
    pub at: Option<(usize, usize)>,
    pub message: String,
}

impl fmt::Display for DiscoverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&crate::site::slash_path(&self.path))?;
        if let Some((line, column)) = self.at {
            write!(f, ":{line}:{column}")?;
        }
        write!(f, ": {}", self.message)
    }
}

impl std::error::Error for DiscoverError {}

/// Finds all pages and collections. Reports every problem, not only the
/// first.
pub fn discover(root: &Path, config: &Config) -> Result<Content, Vec<DiscoverError>> {
    let content_dir = root.join(CONTENT_DIR);
    let canonical = match fs::canonicalize(&content_dir) {
        Ok(path) if path.is_dir() => path,
        _ => {
            return Err(vec![DiscoverError {
                path: CONTENT_DIR.into(),
                at: None,
                message: "the content folder is missing; pages go into `content/`".into(),
            }]);
        }
    };
    let mut walker = Walker {
        config,
        content_root: canonical.clone(),
        visited: HashSet::from([canonical]),
        content: Content::default(),
        errors: Vec::new(),
    };
    walker.walk(&content_dir, Path::new(CONTENT_DIR), &[]);
    if walker.errors.is_empty() {
        Ok(walker.content)
    } else {
        Err(walker.errors)
    }
}

struct Walker<'a> {
    config: &'a Config,
    /// Canonical `content/`; symbolic links must stay inside it.
    content_root: PathBuf,
    /// Canonical folders already read, against symbolic link loops.
    visited: HashSet<PathBuf>,
    content: Content,
    errors: Vec<DiscoverError>,
}

impl Walker<'_> {
    fn error(&mut self, path: &Path, message: impl Into<String>) {
        self.errors.push(DiscoverError {
            path: path.to_owned(),
            at: None,
            message: message.into(),
        });
    }

    /// Reads the folder at `dir` (`rel` relative to the site root), whose
    /// folder names below `content/` are `names`.
    fn walk(&mut self, dir: &Path, rel: &Path, names: &[String]) {
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(err) => return self.error(rel, format!("cannot read the folder: {err}")),
        };
        let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
        entries.sort_by_key(|entry| entry.file_name());

        for entry in entries {
            let file_name = entry.file_name();
            let entry_rel = rel.join(&file_name);
            let Some(file_name) = file_name.to_str() else {
                self.error(&entry_rel, "the name is not valid UTF-8");
                continue;
            };
            if file_name == COLLECTION_FILE || file_name == FROM_DATA_FILE {
                let (lang, rest) = self.split_lang(names);
                match rest.iter().map(|name| segment(name)).collect() {
                    Ok(dirs) => {
                        let dir = MarkedDir {
                            path: rel.to_owned(),
                            dirs,
                            lang: lang.map(str::to_owned),
                        };
                        if file_name == COLLECTION_FILE {
                            self.content.collections.push(dir);
                        } else {
                            self.content.from_data.push(dir);
                        }
                    }
                    Err(message) => self.error(rel, message),
                }
                continue;
            }
            if file_name.starts_with(['.', '_']) {
                continue;
            }

            // Follows symbolic links, as long as they stay inside content/.
            let path = entry.path();
            let canonical = match fs::canonicalize(&path) {
                Ok(canonical) => canonical,
                Err(err) => {
                    self.error(&entry_rel, format!("cannot read it: {err}"));
                    continue;
                }
            };
            if !canonical.starts_with(&self.content_root) {
                self.error(
                    &entry_rel,
                    "a symbolic link that leads outside the content folder",
                );
                continue;
            }

            if canonical.is_dir() {
                if !self.visited.insert(canonical) {
                    self.error(&entry_rel, "a symbolic link loop");
                    continue;
                }
                let mut names = names.to_vec();
                names.push(file_name.to_owned());
                self.walk(&path, &entry_rel, &names);
            } else if let Some(stem) = file_name.strip_suffix(".typ") {
                match self.source(&entry_rel, names, stem) {
                    Ok(source) => self.content.pages.push(source),
                    Err(message) => self.error(&entry_rel, message),
                }
            }
        }
    }

    /// Whether `code` is one of the site's languages, on a site with several.
    fn is_lang(&self, code: &str) -> bool {
        let languages = &self.config.languages;
        languages.len() > 1 && languages.iter().any(|lang| lang == code)
    }

    /// Splits off a top-level language folder from the folder names below
    /// `content/`.
    fn split_lang<'n>(&self, names: &'n [String]) -> (Option<&'n str>, &'n [String]) {
        match names.split_first() {
            Some((first, rest)) if self.is_lang(first) => (Some(first.as_str()), rest),
            _ => (None, names),
        }
    }

    /// The page for the file named `<stem>.typ` in the folders `names`.
    fn source(&self, path: &Path, names: &[String], stem: &str) -> Result<Source, String> {
        let config = self.config;
        let (folder_lang, names) = self.split_lang(names);
        let (stem, suffix_lang) = match stem.rsplit_once('.') {
            Some((base, code)) if self.is_lang(code) => (base, Some(code)),
            _ => (stem, None),
        };
        let lang = match (folder_lang, suffix_lang) {
            (Some(folder), Some(suffix)) if folder != suffix => {
                return Err(format!(
                    "the file name says `{suffix}`, but it is in the `{folder}` language folder"
                ));
            }
            (Some(lang), _) | (None, Some(lang)) => lang.to_owned(),
            (None, None) => config.default_lang.clone(),
        };

        let mut dirs = Vec::new();
        for name in names {
            dirs.push(segment(name)?);
        }
        let name = match stem {
            "index" => None,
            stem => Some(segment(stem)?),
        };
        Ok(Source {
            path: path.to_owned(),
            lang,
            dirs,
            name,
            item: None,
        })
    }
}

/// The URL segment for a file or folder name.
pub(crate) fn segment(name: &str) -> Result<String, String> {
    let slug = typeset_html::slug(name);
    if slug.is_empty() {
        Err(format!(
            "`{name}` has no letters or digits to make a URL from"
        ))
    } else {
        Ok(slug)
    }
}
