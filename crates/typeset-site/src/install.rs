//! Installing and removing themes: `typeset theme add`, `typeset theme
//! remove`, `typeset create --theme`. A theme is fetched into a temporary
//! folder in the site, checked, then moved to `themes/<name>/` and written
//! into [`crate::lock::LOCK_FILE`].

use std::fs;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use crate::builtin_themes;
use crate::config::CONFIG_FILE;
use crate::lock::{self, LOCK_FILE, Lock, LockedTheme};
use crate::templates::THEMES_DIR;
use crate::theme::{Manifest, THEME_FILE};

/// Where themes are fetched to before they are checked, in the site.
const STAGING_DIR: &str = ".typeset/tmp";

/// How the lock file marks a theme typeset comes with.
const BUILTIN_PREFIX: &str = "typeset:";

/// The most a theme may hold: bytes of its files, and files.
pub const MAX_BYTES: u64 = 50 * 1024 * 1024;
pub const MAX_FILES: usize = 10_000;

/// Where a theme comes from, as given to `typeset theme add`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A theme typeset comes with ([`crate::builtin_themes`]): its name.
    Builtin(String),
    /// A git repository; `reference` is the tag, branch or commit after `#`.
    Git {
        url: String,
        reference: Option<String>,
    },
    /// A folder on this machine.
    Dir(PathBuf),
    /// A `.tar.gz` file on this machine.
    ArchiveFile(PathBuf),
    /// A `.tar.gz` file on the web.
    ArchiveUrl(String),
}

impl Source {
    /// Reads `text`; a relative folder or file is taken from `cwd`. The
    /// name of a built-in theme is that theme, as is `typeset:<name>` (how
    /// the lock file writes it); a folder with such a name is `./<name>`.
    pub fn parse(text: &str, cwd: &Path) -> Self {
        if let Some(name) = text.strip_prefix(BUILTIN_PREFIX) {
            return Self::Builtin(name.to_owned());
        }
        if builtin_themes::exists(text) {
            return Self::Builtin(text.to_owned());
        }
        let is_archive = |text: &str| text.ends_with(".tar.gz") || text.ends_with(".tgz");
        let is_url = text.starts_with("https://") || text.starts_with("http://");
        if is_url && is_archive(text) {
            return Self::ArchiveUrl(text.to_owned());
        }
        let is_git = is_url
            || ["git@", "ssh://", "git://", "file://"]
                .iter()
                .any(|prefix| text.starts_with(prefix));
        if is_git {
            let (url, reference) = match text.rsplit_once('#') {
                Some((url, reference)) if !reference.is_empty() => {
                    (url.to_owned(), Some(reference.to_owned()))
                }
                _ => (text.trim_end_matches('#').to_owned(), None),
            };
            return Self::Git { url, reference };
        }
        let path = cwd.join(text);
        if is_archive(text) {
            Self::ArchiveFile(path)
        } else {
            Self::Dir(path)
        }
    }
}

/// A theme that was installed.
#[derive(Debug, Clone)]
pub struct Installed {
    pub name: String,
    pub version: String,
    /// The theme it extends, if that is not installed.
    pub missing_parent: Option<String>,
    /// npm packages its scripts use that the site's `package.json` lacks,
    /// as `typeset add` takes them (`name@range`).
    pub missing_npm: Vec<String>,
}

/// Installs the theme from `source` (as written by the user; relative
/// paths from `cwd`) into the site in `root`, and writes it into the lock
/// file.
pub fn install(root: &Path, source: &str, cwd: &Path) -> Result<Installed, String> {
    typeset_html::guard::catch(&format!("while installing theme `{source}`"), || {
        install_unguarded(root, source, cwd)
    })
    .unwrap_or_else(|crash| Err(format!("{crash}; {}", typeset_html::guard::REPORT)))
}

fn install_unguarded(root: &Path, source: &str, cwd: &Path) -> Result<Installed, String> {
    let parsed = Source::parse(source, cwd);
    let fetched = fetch_theme(root, &parsed)?;
    let Fetched {
        dir,
        manifest,
        raw,
        commit,
        ..
    } = &fetched;
    let name = manifest.name.clone();
    let target = root.join(THEMES_DIR).join(&name);
    if target.exists() {
        return Err(format!(
            "the theme `{name}` is already installed in `{THEMES_DIR}/{name}/`; remove it first \
             with `typeset theme remove {name}`"
        ));
    }
    let hash = lock::tree_hash(dir).map_err(|err| format!("cannot read the theme: {err}"))?;
    let mut lock = Lock::read_or_default(root)?;
    fs::create_dir_all(root.join(THEMES_DIR))
        .and_then(|()| fs::rename(dir, &target))
        .map_err(|err| format!("cannot write `{THEMES_DIR}/{name}/`: {err}"))?;
    let (source, reference) = lock_source(&parsed, source, root);
    lock.set(LockedTheme {
        name: name.clone(),
        version: manifest.version.to_string(),
        source,
        reference,
        commit: commit.clone(),
        hash,
    });
    lock.write(root)?;

    let missing_parent = manifest
        .extends
        .clone()
        .filter(|parent| !root.join(THEMES_DIR).join(parent).is_dir());
    Ok(Installed {
        name,
        version: manifest.version.to_string(),
        missing_parent,
        missing_npm: missing_npm(root, raw),
    })
}

/// A theme fetched into the site's staging folder and checked.
pub(crate) struct Fetched {
    /// Removed with the fetched files when dropped.
    _staging: Staging,
    /// The theme's folder (in the staging folder).
    pub dir: PathBuf,
    pub manifest: Manifest,
    /// `theme.toml` as a table.
    pub raw: toml::Table,
    /// The commit, for git sources.
    pub commit: Option<String>,
}

/// Fetches the theme from `source` and checks its `theme.toml` and the
/// typeset versions it works with.
pub(crate) fn fetch_theme(root: &Path, source: &Source) -> Result<Fetched, String> {
    let staging = Staging::new(root)?;
    let commit = fetch(source, staging.path())?;
    let dir = theme_root(staging.path())?;
    let (manifest, raw) = read_manifest(&dir)?;
    if !manifest.compatible() {
        return Err(format!(
            "the theme `{}` {} works with typeset `{}`, not with this version ({}); install \
             another version of it or update typeset",
            manifest.name,
            manifest.version,
            manifest
                .typeset
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default(),
            env!("CARGO_PKG_VERSION")
        ));
    }
    Ok(Fetched {
        _staging: staging,
        dir,
        manifest,
        raw,
        commit,
    })
}

/// How the lock file records `source` (as `text` was written): git as its
/// address and ref; folders and files relative to the site, so that
/// `typeset theme upgrade` finds them from anywhere.
fn lock_source(source: &Source, text: &str, root: &Path) -> (String, Option<String>) {
    match source {
        Source::Builtin(name) => (format!("{BUILTIN_PREFIX}{name}"), None),
        Source::Git { url, reference } => (url.clone(), reference.clone()),
        Source::Dir(path) | Source::ArchiveFile(path) => {
            let path = relative(path, root);
            // Not the built-in theme of that name.
            if builtin_themes::exists(&path) {
                (format!("./{path}"), None)
            } else {
                (path, None)
            }
        }
        Source::ArchiveUrl(_) => (text.to_owned(), None),
    }
}

/// `path` relative to `base` (`/`-separated), or absolute if they share
/// nothing.
fn relative(path: &Path, base: &Path) -> String {
    let absolute = |path: &Path| -> Vec<std::ffi::OsString> {
        let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
        path.components()
            .map(|component| component.as_os_str().to_owned())
            .collect()
    };
    let (path_parts, base_parts) = (absolute(path), absolute(base));
    let common = path_parts
        .iter()
        .zip(&base_parts)
        .take_while(|(a, b)| a == b)
        .count();
    if common <= 1 {
        return path.to_string_lossy().replace('\\', "/");
    }
    let mut parts: Vec<String> = vec!["..".to_owned(); base_parts.len() - common];
    parts.extend(
        path_parts[common..]
            .iter()
            .map(|part| part.to_string_lossy().into_owned()),
    );
    if parts.is_empty() {
        ".".to_owned()
    } else {
        parts.join("/")
    }
}

/// Removes the theme `name` from `themes/` and the lock file.
pub fn remove(root: &Path, name: &str) -> Result<(), String> {
    let dir = root.join(THEMES_DIR).join(name);
    let mut lock = Lock::read_or_default(root)?;
    let locked = lock.remove(name).is_some();
    if !dir.is_dir() && !locked {
        return Err(format!(
            "there is no theme `{name}` in `{THEMES_DIR}/` or `{LOCK_FILE}`"
        ));
    }
    if dir.is_dir() {
        fs::remove_dir_all(&dir)
            .map_err(|err| format!("cannot remove `{THEMES_DIR}/{name}/`: {err}"))?;
    }
    lock.write(root)
}

/// What uses the theme `name` in the site: the site itself (`site.toml`)
/// and installed themes that extend it.
pub fn users(root: &Path, name: &str) -> Vec<String> {
    let mut users = Vec::new();
    if site_theme(root).as_deref() == Some(name) {
        users.push(format!("the site ({CONFIG_FILE})"));
    }
    for (theme, manifest) in installed_manifests(root) {
        if manifest.and_then(|manifest| manifest.extends).as_deref() == Some(name) {
            users.push(format!("the theme `{theme}`"));
        }
    }
    users
}

/// Every folder in `themes/`, sorted, with its `theme.toml` if it has a
/// valid one.
pub fn installed_manifests(root: &Path) -> Vec<(String, Option<Manifest>)> {
    let Ok(entries) = fs::read_dir(root.join(THEMES_DIR)) else {
        return Vec::new();
    };
    let mut themes: Vec<(String, Option<Manifest>)> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let manifest = read_manifest(&entry.path())
                .ok()
                .map(|(manifest, _)| manifest);
            (name, manifest)
        })
        .collect();
    themes.sort_by(|a, b| a.0.cmp(&b.0));
    themes
}

/// The theme `site.toml` names, if any.
pub fn site_theme(root: &Path) -> Option<String> {
    let text = fs::read_to_string(root.join(CONFIG_FILE)).ok()?;
    let table: toml::Table = toml::from_str(&text).ok()?;
    match table.get("theme")? {
        toml::Value::String(name) => Some(name.clone()),
        toml::Value::Table(table) => table.get("name")?.as_str().map(str::to_owned),
        _ => None,
    }
}

/// Makes `site.toml` use the theme `name`, keeping its comments and
/// layout. Returns whether it changed.
pub fn set_site_theme(root: &Path, name: &str) -> Result<bool, String> {
    let path = root.join(CONFIG_FILE);
    let text =
        fs::read_to_string(&path).map_err(|err| format!("cannot read `{CONFIG_FILE}`: {err}"))?;
    let mut document: toml_edit::DocumentMut = text
        .parse()
        .map_err(|err: toml_edit::TomlError| format!("{CONFIG_FILE}: {}", err.message()))?;
    match document.get_mut("theme") {
        Some(toml_edit::Item::Value(toml_edit::Value::InlineTable(table))) => {
            if table.get("name").and_then(toml_edit::Value::as_str) == Some(name) {
                return Ok(false);
            }
            table.insert("name", name.into());
        }
        Some(toml_edit::Item::Table(table)) => {
            if table.get("name").and_then(toml_edit::Item::as_str) == Some(name) {
                return Ok(false);
            }
            table.insert("name", toml_edit::value(name));
        }
        Some(item) => {
            if item.as_str() == Some(name) {
                return Ok(false);
            }
            let decor = item.as_value().map(|value| value.decor().clone());
            let mut value = toml_edit::Value::from(name);
            if let Some(decor) = decor {
                *value.decor_mut() = decor;
            }
            *item = toml_edit::Item::Value(value);
        }
        None => {
            document.insert("theme", toml_edit::value(name));
        }
    }
    fs::write(&path, document.to_string())
        .map_err(|err| format!("cannot write `{CONFIG_FILE}`: {err}"))?;
    Ok(true)
}

/// A folder in [`STAGING_DIR`], removed when dropped.
pub(crate) struct Staging(PathBuf);

impl Staging {
    pub(crate) fn new(root: &Path) -> Result<Self, String> {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let dir = root.join(STAGING_DIR).join(format!(
            "theme-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir)
            .map_err(|err| format!("cannot create `{}`: {err}", dir.display()))?;
        Ok(Self(dir))
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Puts the theme from `source` into `target`. Returns the commit, for git.
fn fetch(source: &Source, target: &Path) -> Result<Option<String>, String> {
    match source {
        Source::Builtin(name) => builtin_themes::write(name, target).map(|()| None),
        Source::Git { url, reference } => git_fetch(url, reference.as_deref(), target).map(Some),
        Source::Dir(dir) => {
            if !dir.is_dir() {
                return Err(format!(
                    "`{}` is not a folder, a `.tar.gz` file or a git address; the themes typeset \
                     comes with are {}",
                    dir.display(),
                    builtin_themes::names()
                ));
            }
            let mut limits = Limits::default();
            copy_dir(dir, target, &mut limits)?;
            Ok(None)
        }
        Source::ArchiveFile(path) => {
            let file = fs::File::open(path)
                .map_err(|err| format!("cannot read `{}`: {err}", path.display()))?;
            unpack(file, target)?;
            Ok(None)
        }
        Source::ArchiveUrl(url) => {
            let data = download(url)?;
            unpack(data.as_slice(), target)?;
            Ok(None)
        }
    }
}

/// Fetches one commit of a git repository with the system's `git`, without
/// its history. Returns the commit.
fn git_fetch(url: &str, reference: Option<&str>, target: &Path) -> Result<String, String> {
    let git = |args: &[&str]| -> Result<String, String> {
        let output = Command::new("git")
            .args(args)
            .current_dir(target)
            .env("GIT_TERMINAL_PROMPT", "0")
            .output()
            .map_err(|err| {
                if err.kind() == io::ErrorKind::NotFound {
                    "installing a theme from a git address needs `git`, which is not installed; \
                     install git, or give a folder or a `.tar.gz` file"
                        .to_owned()
                } else {
                    format!("cannot run git: {err}")
                }
            })?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
        } else {
            Err(format!(
                "git could not fetch `{url}{}`: {}",
                reference.map(|r| format!("#{r}")).unwrap_or_default(),
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
    };
    git(&["init", "--quiet"])?;
    git(&[
        "fetch",
        "--quiet",
        "--depth",
        "1",
        "--",
        url,
        reference.unwrap_or("HEAD"),
    ])?;
    git(&["checkout", "--quiet", "FETCH_HEAD"])?;
    let commit = git(&["rev-parse", "HEAD"])?;
    fs::remove_dir_all(target.join(".git"))
        .map_err(|err| format!("cannot remove `.git` from the fetched theme: {err}"))?;
    Ok(commit)
}

fn download(url: &str) -> Result<Vec<u8>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .user_agent(concat!("typeset/", env!("CARGO_PKG_VERSION")))
        .timeout_global(Some(Duration::from_secs(300)))
        .build()
        .into();
    agent
        .get(url)
        .call()
        .map_err(|err| format!("downloading {url}: {err}"))?
        .into_body()
        .into_with_config()
        .limit(MAX_BYTES)
        .read_to_vec()
        .map_err(|err| format!("downloading {url}: {err}"))
}

/// What has been written so far, against [`MAX_BYTES`] and [`MAX_FILES`].
#[derive(Default)]
pub(crate) struct Limits {
    bytes: u64,
    files: usize,
}

impl Limits {
    fn add(&mut self, bytes: u64) -> Result<(), String> {
        self.bytes += bytes;
        self.files += 1;
        if self.bytes > MAX_BYTES {
            return Err(format!(
                "the theme is larger than {} MB; typeset does not install it",
                MAX_BYTES / 1024 / 1024
            ));
        }
        if self.files > MAX_FILES {
            return Err(format!(
                "the theme has more than {MAX_FILES} files; typeset does not install it"
            ));
        }
        Ok(())
    }
}

/// Copies the folder `from` to `to`, without `.git`. Links are refused.
pub(crate) fn copy_dir(from: &Path, to: &Path, limits: &mut Limits) -> Result<(), String> {
    let fail = |err: io::Error| format!("cannot copy `{}`: {err}", from.display());
    fs::create_dir_all(to).map_err(fail)?;
    for entry in fs::read_dir(from).map_err(fail)? {
        let entry = entry.map_err(fail)?;
        let kind = entry.file_type().map_err(fail)?;
        let name = entry.file_name();
        if kind.is_symlink() {
            return Err(format!(
                "`{}` is a link; a theme may only hold plain files and folders",
                entry.path().display()
            ));
        }
        if kind.is_dir() {
            if name != ".git" {
                copy_dir(&entry.path(), &to.join(&name), limits)?;
            }
        } else {
            limits.add(entry.metadata().map_err(fail)?.len())?;
            fs::copy(entry.path(), to.join(&name)).map_err(fail)?;
        }
    }
    Ok(())
}

/// Unpacks a `.tar.gz` into `target`. Only plain files and folders with
/// relative paths that stay inside `target`; anything else is refused.
fn unpack(data: impl Read, target: &Path) -> Result<(), String> {
    let fail = |err: io::Error| format!("cannot unpack the theme: {err}");
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(data));
    let mut limits = Limits::default();
    for entry in archive.entries().map_err(fail)? {
        let mut entry = entry.map_err(fail)?;
        let kind = entry.header().entry_type();
        // `git archive` and GitHub put a comment header first.
        if kind == tar::EntryType::XGlobalHeader {
            continue;
        }
        let path = entry.path().map_err(fail)?.into_owned();
        let mut relative = PathBuf::new();
        for component in path.components() {
            match component {
                Component::Normal(part) => relative.push(part),
                Component::CurDir => {}
                _ => {
                    return Err(format!(
                        "the archive holds `{}`, a path outside its folder; typeset does not \
                         install it",
                        path.display()
                    ));
                }
            }
        }
        if relative.as_os_str().is_empty() {
            continue;
        }
        let out = target.join(&relative);
        match kind {
            tar::EntryType::Directory => fs::create_dir_all(&out).map_err(fail)?,
            tar::EntryType::Regular | tar::EntryType::Continuous => {
                limits.add(entry.header().size().map_err(fail)?)?;
                if let Some(parent) = out.parent() {
                    fs::create_dir_all(parent).map_err(fail)?;
                }
                let mut file = fs::File::create(&out).map_err(fail)?;
                // Never more than the header said, whatever the data holds.
                let size = entry.header().size().map_err(fail)?;
                io::copy(&mut (&mut entry).take(size), &mut file).map_err(fail)?;
            }
            _ => {
                return Err(format!(
                    "the archive holds `{}`, which is not a plain file or folder (a link?); \
                     typeset does not install it",
                    path.display()
                ));
            }
        }
    }
    Ok(())
}

/// The folder of the fetched theme: `dir`, or its only folder (archives
/// often hold `<name>-<version>/`).
fn theme_root(dir: &Path) -> Result<PathBuf, String> {
    if dir.join(THEME_FILE).is_file() {
        return Ok(dir.to_owned());
    }
    let entries: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|err| format!("cannot read the fetched theme: {err}"))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    if let [only] = entries.as_slice()
        && only.join(THEME_FILE).is_file()
    {
        return Ok(only.clone());
    }
    Err(format!(
        "this is not a theme: it has no `{THEME_FILE}`; a theme to install needs one, with its \
         name and version"
    ))
}

/// Reads and checks the `theme.toml` in `dir`. Also returns it as a table.
pub(crate) fn read_manifest(dir: &Path) -> Result<(Manifest, toml::Table), String> {
    let path = dir.join(THEME_FILE);
    let text =
        fs::read_to_string(&path).map_err(|err| format!("cannot read `{THEME_FILE}`: {err}"))?;
    // A file that is not TOML fails below, with its line.
    let raw: toml::Table = toml::from_str(&text).unwrap_or_default();
    let name = raw
        .get("name")
        .and_then(toml::Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let manifest =
        Manifest::parse(&text, &name, Path::new(THEME_FILE)).map_err(|err| err.to_string())?;
    Ok((manifest, raw))
}

/// The theme's `[npm]` packages that the site's `package.json` lacks.
fn missing_npm(root: &Path, manifest: &toml::Table) -> Vec<String> {
    let Some(npm) = manifest.get("npm").and_then(toml::Value::as_table) else {
        return Vec::new();
    };
    let package: serde_json::Value = fs::read_to_string(root.join(crate::npm::MANIFEST))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let has = |name: &str| {
        ["dependencies", "devDependencies"]
            .iter()
            .any(|field| package[field].get(name).is_some())
    };
    npm.iter()
        .filter(|(name, _)| !has(name))
        .map(|(name, range)| format!("{name}@{}", range.as_str().unwrap_or("latest")))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sources_are_told_apart() {
        let cwd = Path::new("/site");
        assert_eq!(
            Source::parse("https://example.com/t.git#v1.0", cwd),
            Source::Git {
                url: "https://example.com/t.git".into(),
                reference: Some("v1.0".into())
            }
        );
        assert_eq!(
            Source::parse("git@example.com:a/t.git", cwd),
            Source::Git {
                url: "git@example.com:a/t.git".into(),
                reference: None
            }
        );
        assert_eq!(
            Source::parse("https://example.com/t-1.0.tar.gz", cwd),
            Source::ArchiveUrl("https://example.com/t-1.0.tar.gz".into())
        );
        assert_eq!(
            Source::parse("../t.tgz", cwd),
            Source::ArchiveFile(PathBuf::from("/site/../t.tgz"))
        );
        assert_eq!(
            Source::parse("themes-src/t", cwd),
            Source::Dir(PathBuf::from("/site/themes-src/t"))
        );
    }
}
