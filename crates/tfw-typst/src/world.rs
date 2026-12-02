//! The Typst `World`: files, fonts, packages and the current date.
//!
//! An [`Environment`] is created once per site and shared by all pages: it
//! owns the library, fonts and the file cache. A [`PageWorld`] is a cheap
//! per-page view that only adds which file is the main file. This lets pages
//! compile in parallel while sharing every loaded file and font.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use typst_kit::datetime::Time;
use typst_kit::files::{FileLoader, FileStore};
use typst_kit::fonts::FontStore;
use typst_library::diag::FileResult;
use typst_library::foundations::{Bytes, Datetime, Duration};
use typst_library::text::{Font, FontBook};
use typst_library::{Library, World};
use typst_syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst_utils::LazyHash;

use crate::packages::{PackageOptions, Packages};
use crate::sandbox::SandboxRoot;

/// How to set up an [`Environment`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvironmentOptions {
    /// The project root. Typst code cannot read files outside of it.
    pub root: PathBuf,
    /// Extra font directories, scanned recursively. They take precedence over
    /// system and embedded fonts.
    pub font_dirs: Vec<PathBuf>,
    /// Whether to use fonts installed on the system. Off by default because
    /// it makes output depend on the machine (FOG-4).
    pub system_fonts: bool,
    /// Package lookup.
    pub packages: PackageOptions,
    /// Fixed current time as a Unix timestamp (e.g. from `SOURCE_DATE_EPOCH`)
    /// for reproducible builds. `None` uses the system clock.
    pub now: Option<i64>,
}

impl EnvironmentOptions {
    /// Standard options for a project root: `fonts/` as font directory,
    /// standard package lookup, no system fonts, system clock.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        Self {
            font_dirs: vec![root.join("fonts")],
            system_fonts: false,
            packages: PackageOptions::standard(&root),
            now: None,
            root,
        }
    }
}

/// An error while creating an [`Environment`].
#[derive(Debug, thiserror::Error)]
pub enum EnvironmentError {
    /// The project root does not exist or cannot be accessed.
    #[error("cannot open project root `{path}`: {source}")]
    Root {
        /// The configured root.
        path: PathBuf,
        /// The underlying error.
        source: io::Error,
    },
    /// The fixed timestamp is out of range.
    #[error("invalid fixed timestamp {0}")]
    Timestamp(i64),
}

/// Shared compilation environment for one site.
pub struct Environment {
    root: SandboxRoot,
    library: LazyHash<Library>,
    fonts: FontStore,
    files: FileStore<Loader>,
    time: Time,
}

impl Environment {
    /// Creates the environment: loads fonts and prepares file and package access.
    pub fn new(options: &EnvironmentOptions) -> Result<Self, EnvironmentError> {
        let root = SandboxRoot::new(&options.root).map_err(|source| EnvironmentError::Root {
            path: options.root.clone(),
            source,
        })?;

        let time = match options.now {
            Some(ts) => Time::fixed_timestamp(ts).map_err(|_| EnvironmentError::Timestamp(ts))?,
            None => Time::system(),
        };

        // Order matters for fallback: project fonts, then system, then embedded.
        let mut fonts = FontStore::new();
        for dir in options.font_dirs.iter().filter(|dir| dir.is_dir()) {
            fonts.extend(typst_kit::fonts::scan(dir));
        }
        if options.system_fonts {
            fonts.extend(typst_kit::fonts::system());
        }
        fonts.extend(typst_kit::fonts::embedded());

        let loader = Loader {
            project: root.clone(),
            packages: Packages::new(&options.packages),
        };

        Ok(Self {
            root,
            library: LazyHash::new(crate::routines::library()),
            fonts,
            files: FileStore::new(loader),
            time,
        })
    }

    /// The canonical project root.
    pub fn root(&self) -> &Path {
        self.root.path()
    }
}

/// Loads project files from the sandboxed root and package files from packages.
struct Loader {
    project: SandboxRoot,
    packages: Packages,
}

impl FileLoader for Loader {
    fn load(&self, id: FileId) -> FileResult<Bytes> {
        match id.root() {
            VirtualRoot::Project => self.project.load(id.vpath()),
            VirtualRoot::Package(spec) if spec.namespace == crate::tfw_pkg::NAMESPACE => {
                crate::tfw_pkg::load(spec, id.vpath())
            }
            VirtualRoot::Package(spec) => self.packages.obtain(spec)?.load(id.vpath()),
        }
    }
}

/// The world for compiling one page of a site.
pub(crate) struct PageWorld<'a> {
    env: &'a Environment,
    main: FileId,
    data: &'a SiteData,
    /// Whether the page read `page.json` or `index.json`.
    read_index: AtomicBool,
}

impl<'a> PageWorld<'a> {
    /// Creates a world whose main file is `path`, which must be inside the
    /// project root (absolute, or relative to the root).
    pub(crate) fn new(env: &'a Environment, path: &Path, data: &'a SiteData) -> Option<Self> {
        let absolute = env.root().join(path);
        let vpath = VirtualPath::virtualize(env.root(), &absolute).ok()?;
        let main = RootedPath::new(VirtualRoot::Project, vpath).intern();
        Some(Self {
            env,
            main,
            data,
            read_index: AtomicBool::new(false),
        })
    }

    /// Whether the page used data that depends on other pages.
    pub(crate) fn read_index(&self) -> bool {
        self.read_index.load(Ordering::Relaxed)
    }

    /// The site data files of `@tfw/web`, which differ from page to page.
    fn data_file(&self, id: FileId) -> Option<Bytes> {
        let VirtualRoot::Package(spec) = id.root() else {
            return None;
        };
        if spec.namespace != crate::tfw_pkg::NAMESPACE || spec.name != "web" {
            return None;
        }
        let text = match id.vpath().get_without_slash() {
            "data/site.json" => &self.data.site,
            "data/page.json" => &self.data.page,
            "data/index.json" => &self.data.index,
            _ => return None,
        };
        if !id.vpath().get_without_slash().ends_with("site.json") {
            self.read_index.store(true, Ordering::Relaxed);
        }
        Some(Bytes::new(Json(text.clone())))
    }
}

/// Shared JSON text as file contents, without copying it for every page.
struct Json(Arc<str>);

impl AsRef<[u8]> for Json {
    fn as_ref(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

/// What a page can know about its site, as JSON, for the `@tfw/web` package.
/// The site engine provides it; a page compiled on its own gets empty data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteData {
    /// Site settings: `site` in Typst.
    pub site: Arc<str>,
    /// The page itself: `page()` in Typst.
    pub page: Arc<str>,
    /// All pages: `pages()` in Typst. Shared by all pages.
    pub index: Arc<str>,
}

impl Default for SiteData {
    fn default() -> Self {
        Self {
            site: "{}".into(),
            page: "{}".into(),
            index: "{\"pages\": [], \"collections\": {}, \"taxonomies\": {}}".into(),
        }
    }
}

impl World for PageWorld<'_> {
    fn library(&self) -> &LazyHash<Library> {
        &self.env.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        self.env.fonts.book()
    }

    fn main(&self) -> FileId {
        self.main
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        self.env.files.source(id)
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        match self.data_file(id) {
            Some(bytes) => Ok(bytes),
            None => self.env.files.file(id),
        }
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.env.fonts.font(index)
    }

    fn today(&self, offset: Option<Duration>) -> Option<Datetime> {
        self.env.time.today(offset)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use typst_library::diag::FileError;

    use super::*;
    use typst_library::diag::PackageError;

    fn env_in(dir: &Path) -> Environment {
        let mut options = EnvironmentOptions::new(dir);
        options.packages = PackageOptions {
            dirs: vec![dir.join("vendor/packages")],
            cache: None,
            online: false,
        };
        options.now = Some(1_764_547_200); // 2025-12-01T00:00:00Z
        Environment::new(&options).unwrap()
    }

    #[test]
    fn missing_root_is_an_error() {
        let options = EnvironmentOptions::new("/definitely/not/here");
        assert!(matches!(
            Environment::new(&options),
            Err(EnvironmentError::Root { .. })
        ));
    }

    #[test]
    fn main_source_is_loaded() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("content")).unwrap();
        fs::write(dir.path().join("content/a.typ"), "= Hello").unwrap();
        let env = env_in(dir.path());
        let data = SiteData::default();
        let world = PageWorld::new(&env, Path::new("content/a.typ"), &data).unwrap();
        assert_eq!(world.source(world.main()).unwrap().text(), "= Hello");
    }

    #[test]
    fn main_outside_root_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let env = env_in(dir.path());
        let data = SiteData::default();
        assert!(PageWorld::new(&env, Path::new("/etc/passwd"), &data).is_none());
    }

    #[test]
    fn package_files_are_loaded_from_vendor() {
        let dir = tempfile::tempdir().unwrap();
        let pkg = dir.path().join("vendor/packages/preview/foo/0.1.0");
        fs::create_dir_all(&pkg).unwrap();
        fs::write(pkg.join("lib.typ"), "#let x = 1").unwrap();
        fs::write(dir.path().join("main.typ"), "").unwrap();
        let env = env_in(dir.path());
        let data = SiteData::default();
        let world = PageWorld::new(&env, Path::new("main.typ"), &data).unwrap();
        let id = RootedPath::new(
            VirtualRoot::Package("@preview/foo:0.1.0".parse().unwrap()),
            VirtualPath::new("lib.typ").unwrap(),
        )
        .intern();
        assert_eq!(world.source(id).unwrap().text(), "#let x = 1");
    }

    #[test]
    fn tfw_packages_are_built_in_and_cannot_be_overridden() {
        let dir = tempfile::tempdir().unwrap();
        let pkg = dir.path().join("vendor/packages/tfw/web/0.1.0");
        fs::create_dir_all(&pkg).unwrap();
        fs::write(pkg.join("lib.typ"), "#let fake = 1").unwrap();
        fs::write(dir.path().join("main.typ"), "").unwrap();
        let env = env_in(dir.path());
        let data = SiteData::default();
        let world = PageWorld::new(&env, Path::new("main.typ"), &data).unwrap();
        let file = |spec: &str, path: &str| {
            RootedPath::new(
                VirtualRoot::Package(spec.parse().unwrap()),
                VirtualPath::new(path).unwrap(),
            )
            .intern()
        };
        let lib = world.source(file("@tfw/web:0.1.0", "lib.typ")).unwrap();
        assert!(lib.text().contains("#let class("));
        assert!(matches!(
            world.file(file("@tfw/web:9.9.9", "lib.typ")),
            Err(FileError::Package(PackageError::NotFound(_)))
        ));
        assert!(matches!(
            world.file(file("@tfw/web:0.1.0", "missing.typ")),
            Err(FileError::NotFound(_))
        ));
    }

    #[test]
    fn missing_package_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("main.typ"), "").unwrap();
        let env = env_in(dir.path());
        let data = SiteData::default();
        let world = PageWorld::new(&env, Path::new("main.typ"), &data).unwrap();
        let id = RootedPath::new(
            VirtualRoot::Package("@preview/nope:0.1.0".parse().unwrap()),
            VirtualPath::new("lib.typ").unwrap(),
        )
        .intern();
        assert!(matches!(world.file(id), Err(FileError::Package(_))));
    }

    #[test]
    fn fixed_time_gives_fixed_date() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("main.typ"), "").unwrap();
        let env = env_in(dir.path());
        let data = SiteData::default();
        let world = PageWorld::new(&env, Path::new("main.typ"), &data).unwrap();
        let today = world.today(None).unwrap();
        assert_eq!(
            (today.year(), today.month(), today.day()),
            (Some(2025), Some(12), Some(1))
        );
    }

    #[test]
    fn embedded_fonts_are_available() {
        let dir = tempfile::tempdir().unwrap();
        let env = env_in(dir.path());
        assert!(env.fonts.book().families().count() >= 3);
    }
}
