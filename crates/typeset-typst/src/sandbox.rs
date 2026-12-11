//! A file system root that nothing can escape, not even through symlinks.
//!
//! `typst_kit::files::FsRoot` rejects `..` but documents that symlinks can
//! still point outside the root. Requirement FOG-8 forbids that, so every
//! resolved path is canonicalized and checked against the canonical root.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use typst_library::diag::{FileError, FileResult};
use typst_library::foundations::Bytes;
use typst_syntax::VirtualPath;

/// A directory from which files are served, sandboxed.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct SandboxRoot {
    /// Canonical (absolute, symlink-free) path of the root.
    root: PathBuf,
}

impl SandboxRoot {
    /// Creates a sandbox rooted at an existing directory.
    pub(crate) fn new(root: &Path) -> io::Result<Self> {
        Ok(Self {
            root: fs::canonicalize(root)?,
        })
    }

    /// The canonical root path.
    pub(crate) fn path(&self) -> &Path {
        &self.root
    }

    /// Loads the file at `vpath`, refusing anything outside the root.
    pub(crate) fn load(&self, vpath: &VirtualPath) -> FileResult<Bytes> {
        let path = vpath.realize(&self.root).map_err(FileError::from)?;
        let real = fs::canonicalize(&path).map_err(|e| FileError::from_io(e, &path))?;
        if !real.starts_with(&self.root) {
            return Err(FileError::AccessDenied);
        }
        if fs::metadata(&real)
            .map_err(|e| FileError::from_io(e, &path))?
            .is_dir()
        {
            return Err(FileError::IsDirectory);
        }
        fs::read(&real)
            .map(Bytes::new)
            .map_err(|e| FileError::from_io(e, &path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vpath(s: &str) -> VirtualPath {
        VirtualPath::new(s).unwrap()
    }

    #[test]
    fn loads_file_inside_root() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.typ"), "hi").unwrap();
        let root = SandboxRoot::new(dir.path()).unwrap();
        assert_eq!(root.load(&vpath("a.typ")).unwrap().as_slice(), b"hi");
    }

    #[test]
    fn missing_file_is_not_found() {
        let dir = tempfile::tempdir().unwrap();
        let root = SandboxRoot::new(dir.path()).unwrap();
        assert!(matches!(
            root.load(&vpath("nope.typ")),
            Err(FileError::NotFound(_))
        ));
    }

    #[test]
    fn directory_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("sub")).unwrap();
        let root = SandboxRoot::new(dir.path()).unwrap();
        assert_eq!(root.load(&vpath("sub")), Err(FileError::IsDirectory));
    }

    #[cfg(unix)]
    #[test]
    fn symlink_escaping_the_root_is_denied() {
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("secret"), "s").unwrap();
        let dir = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path().join("secret"), dir.path().join("link")).unwrap();
        let root = SandboxRoot::new(dir.path()).unwrap();
        assert_eq!(root.load(&vpath("link")), Err(FileError::AccessDenied));
    }

    #[cfg(unix)]
    #[test]
    fn symlink_inside_the_root_is_allowed() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("real.typ"), "ok").unwrap();
        std::os::unix::fs::symlink(dir.path().join("real.typ"), dir.path().join("link.typ"))
            .unwrap();
        let root = SandboxRoot::new(dir.path()).unwrap();
        assert_eq!(root.load(&vpath("link.typ")).unwrap().as_slice(), b"ok");
    }
}
