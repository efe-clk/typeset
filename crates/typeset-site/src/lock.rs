//! `typeset.lock`: where each installed theme came from, and a hash of its
//! files, so that a changed or missing theme is noticed.

use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::templates::THEMES_DIR;

/// The lock file, in the site's root.
pub const LOCK_FILE: &str = "typeset.lock";

/// The format of [`LOCK_FILE`].
const LOCK_VERSION: u32 = 1;

const HEADER: &str = "# Written by `typeset theme`; do not edit it by hand.\n\n";

/// The contents of [`LOCK_FILE`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lock {
    version: u32,
    /// Sorted by name.
    #[serde(default, rename = "theme", skip_serializing_if = "Vec::is_empty")]
    pub themes: Vec<LockedTheme>,
}

/// One installed theme.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LockedTheme {
    pub name: String,
    pub version: String,
    /// What was given to `typeset theme add`, without `#ref`.
    pub source: String,
    /// The `#ref` asked for (a tag, branch or commit), for git sources.
    #[serde(default, rename = "ref", skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    /// The commit that `ref` was, for git sources.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// [`tree_hash`] of the theme's folder when it was installed.
    pub hash: String,
}

impl Lock {
    /// Reads the site's lock file; `None` if it has none.
    pub fn read(root: &Path) -> Result<Option<Self>, String> {
        let path = root.join(LOCK_FILE);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(format!("cannot read `{LOCK_FILE}`: {err}")),
        };
        typeset_html::guard::catch(&format!("while reading `{LOCK_FILE}`"), || {
            let lock: Self = toml::from_str(&text).map_err(|err| {
                let line = err
                    .span()
                    .map(|span| format!(":{}", text[..span.start].lines().count().max(1)))
                    .unwrap_or_default();
                format!("{LOCK_FILE}{line}: {}", err.message())
            })?;
            if lock.version != LOCK_VERSION {
                return Err(format!(
                    "{LOCK_FILE}: `version` {} is not supported; this version of typeset reads \
                     `version = {LOCK_VERSION}`",
                    lock.version
                ));
            }
            Ok(Some(lock))
        })
        .unwrap_or_else(|crash| Err(format!("{crash}; {}", typeset_html::guard::REPORT)))
    }

    /// Reads the site's lock file, or an empty one.
    pub fn read_or_default(root: &Path) -> Result<Self, String> {
        Ok(Self::read(root)?.unwrap_or_default())
    }

    /// Writes the lock file; removes it when no theme is left.
    pub fn write(&self, root: &Path) -> Result<(), String> {
        let path = root.join(LOCK_FILE);
        if self.themes.is_empty() {
            return match fs::remove_file(&path) {
                Err(err) if err.kind() != io::ErrorKind::NotFound => {
                    Err(format!("cannot remove `{LOCK_FILE}`: {err}"))
                }
                _ => Ok(()),
            };
        }
        let lock = Self {
            version: LOCK_VERSION,
            themes: self.themes.clone(),
        };
        let text =
            toml::to_string(&lock).map_err(|err| format!("cannot write `{LOCK_FILE}`: {err}"))?;
        fs::write(&path, format!("{HEADER}{text}"))
            .map_err(|err| format!("cannot write `{LOCK_FILE}`: {err}"))
    }

    pub fn get(&self, name: &str) -> Option<&LockedTheme> {
        self.themes.iter().find(|theme| theme.name == name)
    }

    /// Adds `theme`, or replaces the one with its name.
    pub fn set(&mut self, theme: LockedTheme) {
        self.remove(&theme.name);
        self.themes.push(theme);
        self.themes.sort_by(|a, b| a.name.cmp(&b.name));
    }

    pub fn remove(&mut self, name: &str) -> Option<LockedTheme> {
        let index = self.themes.iter().position(|theme| theme.name == name)?;
        Some(self.themes.remove(index))
    }
}

/// A hash of every file below `dir`: their paths (sorted, `/`-separated)
/// and contents. `blake3:<hex>`.
pub fn tree_hash(dir: &Path) -> io::Result<String> {
    let files = files(dir)?;
    let mut hasher = blake3::Hasher::new();
    for path in files {
        let data = fs::read(dir.join(&path))?;
        hasher.update(path.as_bytes());
        hasher.update(&[0]);
        hasher.update(&(data.len() as u64).to_le_bytes());
        hasher.update(&data);
    }
    Ok(format!("blake3:{}", hasher.finalize().to_hex()))
}

/// The files below `dir`, as sorted `/`-separated relative paths.
pub fn files(dir: &Path) -> io::Result<Vec<String>> {
    let mut files = Vec::new();
    collect(dir, "", &mut files)?;
    files.sort();
    Ok(files)
}

fn collect(dir: &Path, prefix: &str, files: &mut Vec<String>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{prefix}{name}");
        let kind = entry.file_type()?;
        if kind.is_dir() {
            collect(&entry.path(), &format!("{path}/"), files)?;
        } else if kind.is_file() {
            files.push(path);
        }
    }
    Ok(())
}

/// What the lock file says about the installed themes.
#[derive(Debug, Default)]
pub struct LockCheck {
    /// Themes in the lock file whose folder is missing, or an unreadable
    /// lock file.
    pub errors: Vec<String>,
    /// Themes whose files changed since they were installed.
    pub warnings: Vec<String>,
    /// How many themes matched the lock file.
    pub matching: usize,
}

/// Compares the site's themes with its lock file. Nothing to say if the
/// site has no lock file.
pub fn check(root: &Path) -> LockCheck {
    let mut result = LockCheck::default();
    let lock = match Lock::read(root) {
        Ok(Some(lock)) => lock,
        Ok(None) => return result,
        Err(message) => {
            result.errors.push(message);
            return result;
        }
    };
    for theme in &lock.themes {
        let dir = Path::new(THEMES_DIR).join(&theme.name);
        if !root.join(&dir).is_dir() {
            result.errors.push(format!(
                "{LOCK_FILE} names the theme `{}`, but `{}/` is missing; install it again with \
                 `typeset theme add {}`",
                theme.name,
                dir.to_string_lossy().replace('\\', "/"),
                source_with_ref(theme)
            ));
            continue;
        }
        match tree_hash(&root.join(&dir)) {
            Ok(hash) if hash == theme.hash => result.matching += 1,
            Ok(_) => result.warnings.push(format!(
                "the files of the theme `{}` changed since it was installed (they no longer \
                 match {LOCK_FILE}); to change a theme's file, put a copy of it in the site \
                 instead",
                theme.name
            )),
            Err(err) => result
                .errors
                .push(format!("cannot read the theme `{}`: {err}", theme.name)),
        }
    }
    result
}

/// The source as `typeset theme add` takes it: with `#ref`, if any.
pub fn source_with_ref(theme: &LockedTheme) -> String {
    match &theme.reference {
        Some(reference) => format!("{}#{reference}", theme.source),
        None => theme.source.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme(name: &str) -> LockedTheme {
        LockedTheme {
            name: name.into(),
            version: "1.0.0".into(),
            source: format!("https://example.com/{name}.git"),
            reference: Some("v1.0.0".into()),
            commit: Some("abc".into()),
            hash: "blake3:00".into(),
        }
    }

    #[test]
    fn locks_round_trip_sorted() {
        let dir = tempfile::tempdir().unwrap();
        let mut lock = Lock::default();
        lock.set(theme("zeta"));
        lock.set(theme("alpha"));
        lock.write(dir.path()).unwrap();
        let text = fs::read_to_string(dir.path().join(LOCK_FILE)).unwrap();
        assert!(text.starts_with(HEADER), "{text}");
        assert!(
            text.find("alpha").unwrap() < text.find("zeta").unwrap(),
            "{text}"
        );
        assert!(text.contains("ref = \"v1.0.0\""), "{text}");
        let read = Lock::read(dir.path()).unwrap().unwrap();
        assert_eq!(read.themes, lock.themes);
        lock.remove("alpha");
        lock.remove("zeta");
        lock.write(dir.path()).unwrap();
        assert!(!dir.path().join(LOCK_FILE).exists());
    }

    #[test]
    fn tree_hashes_see_names_and_contents() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("a")).unwrap();
        fs::write(dir.path().join("a/b.txt"), "x").unwrap();
        let first = tree_hash(dir.path()).unwrap();
        assert_eq!(first, tree_hash(dir.path()).unwrap());
        fs::write(dir.path().join("a/b.txt"), "y").unwrap();
        let second = tree_hash(dir.path()).unwrap();
        assert_ne!(first, second);
        fs::rename(dir.path().join("a/b.txt"), dir.path().join("a/c.txt")).unwrap();
        assert_ne!(second, tree_hash(dir.path()).unwrap());
    }
}
