//! The site's files, for the panel.
//!
//! - Nothing outside the site's folder can be reached: paths are relative
//!   and plain (no `..`), and Linux itself refuses to follow a link out of
//!   the folder (`openat2` with `RESOLVE_BENEATH` and `RESOLVE_NO_SYMLINKS`),
//!   even one made while a path is being checked.
//! - Nothing in it that is not the site's source can be reached either:
//!   `.git/`, `.typeset/`, `node_modules/`, the output folder, hidden files.
//! - A file is saved over the version it was opened as, by the hash of its
//!   contents: if it changed on disk since (another editor, git), nothing is
//!   written and the panel gets the version on disk.
//! - A save replaces the file in one step, so a build never sees half of it.

use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use rustix::fs::{AtFlags, FileType, Mode, OFlags, RenameFlags, ResolveFlags};
use rustix::io::Errno;
use serde::Serialize;
use typeset_server::TEMPORARY_PREFIX;
use typeset_site::output::DEFAULT_OUT_DIR;

/// The largest text file the panel opens or saves.
pub(crate) const MAX_TEXT: usize = 8 * 1024 * 1024;

/// Folders at the top of a site that hold what programs make.
const MADE: &[&str] = &[DEFAULT_OUT_DIR, "target"];

/// Folders that are closed wherever they are: a theme can have its own.
const CLOSED: &[&str] = &[".git", ".typeset", "node_modules"];

/// The path of a source file of the site: relative to it, with `/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SitePath(String);

impl SitePath {
    pub(crate) fn new(path: &str) -> Result<Self, FileError> {
        let is_closed = |part: &str| CLOSED.iter().any(|name| part.eq_ignore_ascii_case(name));
        let is_plain = |part: &str| {
            !matches!(part, "" | "." | "..")
                && !part.contains('\\')
                && !part.chars().any(char::is_control)
        };
        let first = path.split('/').next().unwrap_or_default();
        if !path.split('/').all(is_plain)
            || path.split('/').any(is_closed)
            || first.starts_with('.')
            || MADE.contains(&first)
        {
            return Err(FileError::Closed(path.to_owned()));
        }
        Ok(Self(path.to_owned()))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    /// The folder it is in (`.` for the site's own) and its name there.
    fn split(&self) -> (&str, &str) {
        self.0.rsplit_once('/').unwrap_or((".", &self.0))
    }
}

/// A text file as the panel opened it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct TextFile {
    pub(crate) path: String,
    pub(crate) text: String,
    /// Which version of the file this is: the hash of its contents.
    pub(crate) hash: String,
}

/// Why a file could not be read or saved.
#[derive(Debug, thiserror::Error)]
pub(crate) enum FileError {
    /// Outside the site, or not its source.
    #[error("the panel does not open `{0}`")]
    Closed(String),
    #[error("there is no file `{0}`")]
    Missing(String),
    #[error("`{0}` is not a text file")]
    NotText(String),
    #[error("`{0}` is not a picture")]
    NotPicture(String),
    #[error("`{0}` is too large")]
    TooLarge(String),
    /// The file on disk is not the version it would be saved over.
    #[error("the file changed since it was opened")]
    Conflict {
        /// What is there now; none if the file is gone.
        current: Option<TextFile>,
    },
    #[error("cannot {what} `{path}`: {source}")]
    Io {
        what: &'static str,
        path: String,
        source: std::io::Error,
    },
}

/// The site's folder. Files are opened below its file descriptor.
pub(crate) struct SiteFiles {
    dir: OwnedFd,
    /// One save at a time: each compares the file first.
    saving: Mutex<()>,
}

impl SiteFiles {
    pub(crate) fn open(root: &Path) -> std::io::Result<Self> {
        let flags = OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC;
        Ok(Self {
            dir: rustix::fs::open(root, flags, Mode::empty())?,
            saving: Mutex::new(()),
        })
    }

    /// Opens a text file.
    pub(crate) fn read_text(&self, path: &SitePath) -> Result<TextFile, FileError> {
        let shown = || path.0.clone();
        let bytes = self.read(path, MAX_TEXT)?;
        let hash = hash(&bytes);
        match String::from_utf8(bytes) {
            Ok(text) if !text.contains('\0') => Ok(TextFile {
                path: shown(),
                text,
                hash,
            }),
            _ => Err(FileError::NotText(shown())),
        }
    }

    /// Reads a file of at most `most` bytes.
    pub(crate) fn read(&self, path: &SitePath, most: usize) -> Result<Vec<u8>, FileError> {
        let shown = || path.0.clone();
        let failed = |source: std::io::Error| io_error("read", path, source);
        // Not blocking: a named pipe would wait for its other end.
        let file = self
            .below(path.as_str(), OFlags::RDONLY | OFlags::NONBLOCK)
            .map_err(|errno| refused("read", path, errno))?;
        let stat = rustix::fs::fstat(&file).map_err(|errno| failed(errno.into()))?;
        if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
            return Err(FileError::Missing(shown()));
        }
        let mut bytes = Vec::new();
        File::from(file)
            .take(most as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(failed)?;
        if bytes.len() > most {
            return Err(FileError::TooLarge(shown()));
        }
        Ok(bytes)
    }

    /// Saves `text` over the version of the file with the hash `base`;
    /// without one, as a new file (its folders are made too). Returns the
    /// new version's hash.
    pub(crate) fn save_text(
        &self,
        path: &SitePath,
        text: &str,
        base: Option<&str>,
    ) -> Result<String, FileError> {
        let _one = self.saving.lock().unwrap_or_else(PoisonError::into_inner);
        let failed = |errno: Errno| refused("save", path, errno);
        let current = self.expect(path, base)?;
        if current.is_some_and(|file| file.text == text) {
            return Ok(hash(text.as_bytes()));
        }
        let (folder, name) = path.split();
        if base.is_none() && folder != "." {
            self.make_folder(folder).map_err(failed)?;
        }
        let folder = self
            .below(folder, OFlags::PATH | OFlags::DIRECTORY)
            .map_err(failed)?;
        let new = Temporary::write(&folder, text.as_bytes(), mode_of(&folder, name))
            .map_err(|source| io_error("save", path, source))?;
        // Again, now that only the last step is left.
        self.expect(path, base)?;
        // A new file never takes the place of one that appeared meanwhile.
        let flags = match base {
            Some(_) => RenameFlags::empty(),
            None => RenameFlags::NOREPLACE,
        };
        new.rename(name, flags).map_err(failed)?;
        Ok(hash(text.as_bytes()))
    }

    /// Deletes the file, if it is still the version with the hash `base`.
    pub(crate) fn delete(&self, path: &SitePath, base: &str) -> Result<(), FileError> {
        let _one = self.saving.lock().unwrap_or_else(PoisonError::into_inner);
        self.expect(path, Some(base))?;
        let (folder, name) = path.split();
        self.below(folder, OFlags::PATH | OFlags::DIRECTORY)
            .and_then(|folder| rustix::fs::unlinkat(&folder, name, AtFlags::empty()))
            .map_err(|errno| refused("delete", path, errno))
    }

    /// The file, if it is still the version `base` (or still not there).
    fn expect(&self, path: &SitePath, base: Option<&str>) -> Result<Option<TextFile>, FileError> {
        let current = match self.read_text(path) {
            Ok(file) => Some(file),
            Err(FileError::Missing(_)) => None,
            Err(err) => return Err(err),
        };
        if current.as_ref().map(|file| file.hash.as_str()) == base {
            Ok(current)
        } else {
            Err(FileError::Conflict { current })
        }
    }

    /// Makes the folder `path` and those it is in.
    fn make_folder(&self, path: &str) -> Result<(), Errno> {
        let ends = path.match_indices('/').map(|(i, _)| i);
        for end in ends.chain([path.len()]) {
            let (parent, name) = path[..end].rsplit_once('/').unwrap_or((".", &path[..end]));
            let parent = self.below(parent, OFlags::PATH | OFlags::DIRECTORY)?;
            match rustix::fs::mkdirat(&parent, name, Mode::from_raw_mode(0o777)) {
                Ok(()) | Err(Errno::EXIST) => {}
                Err(errno) => return Err(errno),
            }
        }
        Ok(())
    }

    /// Opens `path` without leaving the site's folder.
    fn below(&self, path: &str, flags: OFlags) -> Result<OwnedFd, Errno> {
        rustix::fs::openat2(
            &self.dir,
            path,
            flags | OFlags::CLOEXEC,
            Mode::empty(),
            ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_MAGICLINKS,
        )
    }
}

/// A file being written, under a name nothing looks at; gone when dropped.
struct Temporary<'a> {
    folder: &'a OwnedFd,
    name: String,
    renamed: bool,
}

impl<'a> Temporary<'a> {
    fn write(folder: &'a OwnedFd, data: &[u8], mode: Option<Mode>) -> std::io::Result<Self> {
        let name = format!("{TEMPORARY_PREFIX}{}", crate::access::random_hex::<8>());
        let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC;
        let file = rustix::fs::openat(
            folder,
            name.as_str(),
            flags | OFlags::NOFOLLOW,
            Mode::from_raw_mode(0o666),
        )?;
        let temporary = Self {
            folder,
            name,
            renamed: false,
        };
        if let Some(mode) = mode {
            rustix::fs::fchmod(&file, mode)?;
        }
        let mut file = File::from(file);
        file.write_all(data)?;
        // On disk before it takes the old file's place.
        file.sync_all()?;
        Ok(temporary)
    }

    fn rename(mut self, name: &str, flags: RenameFlags) -> Result<(), Errno> {
        rustix::fs::renameat_with(self.folder, self.name.as_str(), self.folder, name, flags)?;
        self.renamed = true;
        Ok(())
    }
}

impl Drop for Temporary<'_> {
    fn drop(&mut self) {
        if !self.renamed {
            let _ = rustix::fs::unlinkat(self.folder, self.name.as_str(), AtFlags::empty());
        }
    }
}

/// The permissions of a file that is there.
fn mode_of(folder: &OwnedFd, name: &str) -> Option<Mode> {
    let stat = rustix::fs::statat(folder, name, AtFlags::SYMLINK_NOFOLLOW).ok()?;
    Some(Mode::from_raw_mode(stat.st_mode))
}

/// Which version of a file this is.
fn hash(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

fn io_error(what: &'static str, path: &SitePath, source: std::io::Error) -> FileError {
    FileError::Io {
        what,
        path: path.0.clone(),
        source,
    }
}

/// What an error of the system says about `path`.
fn refused(what: &'static str, path: &SitePath, errno: Errno) -> FileError {
    match errno {
        // A link, or a way out of the folder.
        Errno::LOOP | Errno::XDEV => FileError::Closed(path.0.clone()),
        Errno::NOENT | Errno::NOTDIR | Errno::ISDIR => FileError::Missing(path.0.clone()),
        _ => io_error(what, path, errno.into()),
    }
}
