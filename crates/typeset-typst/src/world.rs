//! The Typst `World`: files, fonts, packages and the current date.
//!
//! An [`Environment`] is created once per site and shared by all pages: it
//! owns the library, fonts and the file cache. A [`PageWorld`] is a cheap
//! per-page view that only adds which file is the main file. This lets pages
//! compile in parallel while sharing every loaded file and font.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use typst_kit::datetime::Time;
use typst_kit::files::{FileLoader, FileStore};
use typst_kit::fonts::FontStore;
use typst_library::diag::FileResult;
use typst_library::foundations::{Bytes, Datetime, Duration};
use typst_library::text::{Font, FontBook};
use typst_library::{Library, World};
use typst_syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst_utils::LazyHash;

use crate::packages::{PackageOptions, Packages, UsedPackage};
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
    /// How equations are shown.
    pub math: MathOutput,
    /// The site's theme packages: `@typeset/<name>:0.1.0` is served from
    /// the folder (relative to `root`, with `lib.typ` in it). `theme` is the
    /// site's theme, `theme-<name>` each theme by its name.
    pub theme_packages: Vec<(String, PathBuf)>,
    /// The site's data files, for `data-file()` of `@typeset/web`.
    pub data_files: Vec<DataFile>,
}

/// A data file pages read by its name ([`EnvironmentOptions::data_files`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataFile {
    /// The path below `data/` without the extension: `team`, `org/units`.
    pub name: String,
    /// `toml`, `json`, `yaml`, `yml` or `csv`.
    pub extension: String,
    /// Where it is, relative to the root: `themes/docs/data/team.toml`.
    pub path: PathBuf,
    /// What pages read instead of the file, in the format `extension`: the
    /// data checked against its schema. JSON can have dates ([`DATE_KEY`]).
    pub contents: Option<Arc<str>>,
}

/// An object with this one key is a date where Typst reads JSON, as dates in
/// TOML are: `{"…": "2026-12-01"}` or `"2026-12-01T09:30:00"`.
pub const DATE_KEY: &str = "$__toml_private_datetime";

/// The [`crate::Dependency`] path that stands for the list of data files
/// (which names there are, and where each is), not for a file. Its hash is
/// in [`Environment::data_hashes`]. A file with
/// [`contents`](DataFile::contents) of its own is `<data files>/<name>`.
pub const DATA_LIST: &str = "<data files>";

/// How equations are shown on pages.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MathOutput {
    /// MathML: text that can be selected, read aloud and zoomed. Equations
    /// MathML cannot show (a cancel line, a box inside math) become SVG.
    #[default]
    MathMl,
    /// Always SVG, laid out exactly like in the PDF (for old browsers).
    Svg,
}

impl DataFile {
    /// What stands for a file with [`contents`](Self::contents) among a
    /// page's dependencies.
    fn dependency(&self) -> PathBuf {
        Path::new(DATA_LIST).join(&self.name)
    }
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
            math: MathOutput::default(),
            theme_packages: Vec::new(),
            data_files: Vec::new(),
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
    packages: Arc<Packages>,
    time: Time,
    fingerprint: String,
    font_summary: FontSummary,
    package_options: PackageOptions,
    math: MathOutput,
    /// [`EnvironmentOptions::theme_packages`].
    themes: Arc<[(String, PathBuf)]>,
    /// [`EnvironmentOptions::data_files`], and their names and formats as
    /// `data-file()` reads them.
    data_files: Arc<[DataFile]>,
    data_list: Arc<str>,
    /// [`Environment::data_hashes`].
    data_hashes: Vec<(PathBuf, String)>,
}

/// Which fonts an [`Environment`] has, for `typeset doctor`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FontSummary {
    /// Font families from the site's font folders, sorted, each once.
    pub site_families: Vec<String>,
    /// How many font faces come from the system (with `--system-fonts`).
    pub system_faces: usize,
    /// How many font faces are built into `typeset`.
    pub embedded_faces: usize,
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
        let mut summary = FontSummary::default();
        for dir in options.font_dirs.iter().filter(|dir| dir.is_dir()) {
            for (path, info) in typst_kit::fonts::scan(dir) {
                summary.site_families.push(info.family.clone());
                fonts.push((path, info));
            }
        }
        summary.site_families.sort();
        summary.site_families.dedup();
        if options.system_fonts {
            let system: Vec<_> = typst_kit::fonts::system().collect();
            summary.system_faces = system.len();
            fonts.extend(system);
        }
        let embedded: Vec<_> = typst_kit::fonts::embedded().collect();
        summary.embedded_faces = embedded.len();
        fonts.extend(embedded);

        let packages = Arc::new(Packages::new(&options.packages));
        let themes: Arc<[(String, PathBuf)]> = options.theme_packages.clone().into();
        let data_files: Arc<[DataFile]> = options.data_files.clone().into();
        let data_list: serde_json::Map<String, serde_json::Value> = data_files
            .iter()
            .map(|file| (file.name.clone(), file.extension.clone().into()))
            .collect();
        let mut data_hashes = vec![(
            PathBuf::from(DATA_LIST),
            crate::diag::content_hash(
                data_files
                    .iter()
                    .map(|file| format!("{}\0{}\0{:?}\n", file.name, file.extension, file.path))
                    .collect::<String>()
                    .as_bytes(),
            ),
        )];
        for file in &*data_files {
            if let Some(contents) = &file.contents {
                data_hashes.push((
                    file.dependency(),
                    crate::diag::content_hash(contents.as_bytes()),
                ));
            }
        }
        let loader = Loader {
            project: root.clone(),
            packages: packages.clone(),
            themes: themes.clone(),
            data_files: data_files.clone(),
        };

        Ok(Self {
            root,
            library: LazyHash::new(crate::routines::library()),
            fonts,
            files: FileStore::new(loader),
            packages,
            time,
            fingerprint: fingerprint(options),
            themes,
            data_hashes,
            data_files,
            data_list: serde_json::Value::Object(data_list).to_string().into(),
            font_summary: summary,
            package_options: options.packages.clone(),
            math: options.math,
        })
    }

    /// The canonical project root.
    pub fn root(&self) -> &Path {
        self.root.path()
    }

    /// Identifies everything besides a page's own files that decides how it
    /// compiles: this program, its fonts and where packages come from. A
    /// cached page is valid only for the same fingerprint.
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    /// The dependencies that are no files, with their hashes: the list of
    /// data files ([`DATA_LIST`]) and those with contents of their own.
    pub fn data_hashes(&self) -> &[(PathBuf, String)] {
        &self.data_hashes
    }

    /// Which fonts pages can use.
    pub fn fonts(&self) -> &FontSummary {
        &self.font_summary
    }

    /// How equations are shown.
    pub fn math(&self) -> MathOutput {
        self.math
    }

    /// Where packages are looked up.
    pub fn packages(&self) -> &PackageOptions {
        &self.package_options
    }

    /// Every package pages used so far (the built-in `@typeset` packages are no
    /// packages on disk), in spec order.
    pub fn used_packages(&self) -> Vec<UsedPackage> {
        self.packages.used()
    }

    /// Where a file the World served lives on disk, if it does (not for the
    /// built-in `@typeset` packages).
    pub(crate) fn real_path(&self, id: FileId) -> Option<PathBuf> {
        let root = match id.root() {
            VirtualRoot::Project => self.root.path().to_owned(),
            VirtualRoot::Package(spec) if crate::typeset_pkg::is_built_in(&spec.namespace) => {
                if let Some(file) =
                    crate::typeset_pkg::data_file(spec, id.vpath(), &self.data_files)
                {
                    return Some(match file.contents {
                        Some(_) => file.dependency(),
                        None => self.root.path().join(&file.path),
                    });
                }
                let dir = crate::typeset_pkg::theme_package(spec, &self.themes).ok()??;
                if id.vpath().get_without_slash() == "typst.toml" {
                    return None;
                }
                self.root.path().join(dir)
            }
            VirtualRoot::Package(spec) => self.packages.obtain(spec).ok()?.path().to_owned(),
        };
        id.vpath().realize(&root).ok()
    }

    /// The bytes the World serves for `id`.
    pub(crate) fn bytes(&self, id: FileId) -> Option<Bytes> {
        self.files.file(id).ok()
    }
}

/// See [`Environment::fingerprint`]. The program is identified by its
/// version and its executable's size and modification time, so a rebuilt
/// `typeset` never uses pages cached by an older one.
fn fingerprint(options: &EnvironmentOptions) -> String {
    let mut hasher = blake3::Hasher::new();
    let mut add = |text: &str| {
        hasher.update(text.as_bytes());
        hasher.update(b"\0");
    };
    add("typeset page cache 1");
    add(env!("CARGO_PKG_VERSION"));
    let stamp = |path: &Path| {
        std::fs::metadata(path).ok().map(|meta| {
            let modified = meta
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |time| time.as_nanos());
            format!("{}:{modified}", meta.len())
        })
    };
    if let Some(exe) = std::env::current_exe().ok().and_then(|exe| stamp(&exe)) {
        add(&exe);
    }
    add(&format!("system fonts: {}", options.system_fonts));
    add(&format!("math: {:?}", options.math));
    for (name, dir) in &options.theme_packages {
        add(&format!("theme package: {name}={}", dir.display()));
    }
    for dir in &options.font_dirs {
        let mut files = Vec::new();
        list_files(dir, &mut files);
        files.sort();
        for file in files {
            add(&format!(
                "{}={}",
                file.display(),
                stamp(&file).unwrap_or_default()
            ));
        }
    }
    for dir in &options.packages.dirs {
        add(&format!("packages: {}", dir.display()));
    }
    if let Some(cache) = &options.packages.cache {
        add(&format!("package cache: {}", cache.display()));
    }
    hasher.finalize().to_hex().to_string()
}

fn list_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            list_files(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// Loads project files from the sandboxed root and package files from packages.
struct Loader {
    project: SandboxRoot,
    packages: Arc<Packages>,
    themes: Arc<[(String, PathBuf)]>,
    data_files: Arc<[DataFile]>,
}

impl FileLoader for Loader {
    fn load(&self, id: FileId) -> FileResult<Bytes> {
        let in_project = |path: &Path| {
            let vpath = VirtualPath::new(crate::typeset_pkg::slash(path))
                .map_err(|_| typst_library::diag::FileError::AccessDenied)?;
            self.project.load(&vpath)
        };
        match id.root() {
            VirtualRoot::Project => self.project.load(id.vpath()),
            VirtualRoot::Package(spec) if crate::typeset_pkg::is_built_in(&spec.namespace) => {
                if let Some(file) =
                    crate::typeset_pkg::data_file(spec, id.vpath(), &self.data_files)
                {
                    return match &file.contents {
                        Some(contents) => Ok(Bytes::new(Json(contents.clone()))),
                        None => in_project(&file.path),
                    };
                }
                match crate::typeset_pkg::theme_package(spec, &self.themes)? {
                    // A theme's helpers are a folder with `lib.typ`; the
                    // package manifest is made here.
                    Some(_) if id.vpath().get_without_slash() == "typst.toml" => {
                        Ok(crate::typeset_pkg::theme_manifest(spec))
                    }
                    Some(dir) => in_project(&dir.join(id.vpath().get_without_slash())),
                    None => crate::typeset_pkg::load(spec, id.vpath()),
                }
            }
            VirtualRoot::Package(spec) => self.packages.obtain(spec)?.load(id.vpath()),
        }
    }
}

/// The path of a main file made by typeset ([`PageWorld::generated`]); no
/// project file can have it.
pub(crate) const GENERATED_MAIN: &str = "/<typeset>.typ";

/// The world for compiling one page of a site.
pub(crate) struct PageWorld<'a> {
    env: &'a Environment,
    main: FileId,
    /// The main file's text, when it is not a file but made by typeset.
    generated: Option<Source>,
    data: &'a SiteData,
    /// Whether the page read `page.json` or `index.json`.
    read_index: AtomicBool,
    /// Whether the page read `index.json` (all pages).
    read_pages: AtomicBool,
    /// Whether the page read `site.json`.
    read_site: AtomicBool,
    /// Whether the page read a data file, or looked for one.
    read_data_list: AtomicBool,
    /// Whether the page asked for the current date.
    used_today: AtomicBool,
    /// The files the page read.
    accessed: Mutex<HashSet<FileId>>,
}

impl<'a> PageWorld<'a> {
    /// Creates a world whose main file is `path`, which must be inside the
    /// project root (absolute, or relative to the root).
    pub(crate) fn new(env: &'a Environment, path: &Path, data: &'a SiteData) -> Option<Self> {
        let absolute = env.root().join(path);
        // The root is canonical; the path may name it another way (a
        // symbolic link, or a Windows short name like `RUNNER~1`).
        let vpath = VirtualPath::virtualize(env.root(), &absolute)
            .ok()
            .or_else(|| {
                let real = std::fs::canonicalize(&absolute).ok()?;
                VirtualPath::virtualize(env.root(), &real).ok()
            })?;
        let main = RootedPath::new(VirtualRoot::Project, vpath).intern();
        Some(Self::with_main(env, main, data))
    }

    /// Creates a world whose main file is a file of the built-in `@typeset/web`
    /// package, such as `og.typ`.
    pub(crate) fn built_in(env: &'a Environment, path: &str, data: &'a SiteData) -> Self {
        let spec = crate::typeset_pkg::web_spec();
        let vpath = VirtualPath::new(path).expect("a valid built-in path");
        let main = RootedPath::new(VirtualRoot::Package(spec), vpath).intern();
        Self::with_main(env, main, data)
    }

    /// Creates a world whose main file is `text`, made by typeset. It lives in
    /// the project root as [`GENERATED_MAIN`], so it can include and import
    /// project files by their paths from the root.
    pub(crate) fn generated(env: &'a Environment, text: String, data: &'a SiteData) -> Self {
        let vpath = VirtualPath::new(GENERATED_MAIN).expect("a valid path");
        let main = RootedPath::new(VirtualRoot::Project, vpath).intern();
        let mut world = Self::with_main(env, main, data);
        world.generated = Some(Source::new(main, text));
        world
    }

    /// The same world with only the main file's frontmatter and what is
    /// before it; nothing of it if it has none.
    pub(crate) fn only_head(mut self) -> Option<Self> {
        let source = self.env.files.source(self.main).ok()?;
        let head = crate::field::head(source.text()).unwrap_or_default();
        self.generated = Some(Source::new(self.main, head.to_owned()));
        Some(self)
    }

    fn with_main(env: &'a Environment, main: FileId, data: &'a SiteData) -> Self {
        Self {
            env,
            main,
            generated: None,
            data,
            read_index: AtomicBool::new(false),
            read_pages: AtomicBool::new(false),
            read_site: AtomicBool::new(false),
            read_data_list: AtomicBool::new(false),
            used_today: AtomicBool::new(false),
            accessed: Mutex::new(HashSet::new()),
        }
    }

    /// Whether the page used data that depends on other pages.
    pub(crate) fn read_index(&self) -> bool {
        self.read_index.load(Ordering::Relaxed)
    }

    /// Whether the page read the data of all pages (`pages()` and the
    /// functions built on it), not only its own.
    pub(crate) fn read_pages(&self) -> bool {
        self.read_pages.load(Ordering::Relaxed)
    }

    /// Whether the page read the site settings (`site` in `@typeset/web`).
    pub(crate) fn read_site(&self) -> bool {
        self.read_site.load(Ordering::Relaxed)
    }

    /// Whether the page asked for the current date.
    pub(crate) fn used_today(&self) -> bool {
        self.used_today.load(Ordering::Relaxed)
    }

    /// The files the page read, with where they are and a hash of what was
    /// read, in path order. The built-in `@typeset` packages are left out: they
    /// belong to this program. [`DATA_LIST`] is among them if the page read a
    /// data file: another file may take the name.
    pub(crate) fn dependencies(&self) -> Vec<crate::diag::Dependency> {
        let accessed = self.accessed.lock().expect("not poisoned");
        let mut deps: Vec<crate::diag::Dependency> = accessed
            .iter()
            .filter_map(|&id| {
                let path = self.env.real_path(id)?;
                let bytes = self.env.bytes(id)?;
                Some(crate::diag::Dependency {
                    path,
                    hash: crate::diag::content_hash(&bytes),
                })
            })
            .collect();
        if self.read_data_list.load(Ordering::Relaxed) {
            deps.push(crate::diag::Dependency {
                path: DATA_LIST.into(),
                hash: self.env.data_hashes[0].1.clone(),
            });
        }
        deps.sort_by(|a, b| a.path.cmp(&b.path));
        deps.dedup();
        deps
    }

    /// The site data files of `@typeset/web`, which differ from page to page.
    fn data_file(&self, id: FileId) -> Option<Bytes> {
        let VirtualRoot::Package(spec) = id.root() else {
            return None;
        };
        if !crate::typeset_pkg::is_built_in(&spec.namespace) || spec.name != "web" {
            return None;
        }
        let text = match id.vpath().get_without_slash() {
            "data/site.json" => &self.data.site,
            "data/page.json" => &self.data.page,
            "data/index.json" => &self.data.index,
            "data/item.json" => {
                let item = self.data.item.clone().unwrap_or_else(|| "null".into());
                return Some(Bytes::new(Json(item)));
            }
            "data/files.json" => {
                self.read_data_list.store(true, Ordering::Relaxed);
                return Some(Bytes::new(Json(self.env.data_list.clone())));
            }
            _ => return None,
        };
        if id.vpath().get_without_slash().ends_with("site.json") {
            self.read_site.store(true, Ordering::Relaxed);
        } else {
            if id.vpath().get_without_slash().ends_with("index.json") {
                self.read_pages.store(true, Ordering::Relaxed);
            }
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

/// What a page can know about its site, as JSON, for the `@typeset/web` package.
/// The site engine provides it; a page compiled on its own gets empty data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteData {
    /// Site settings: `site` in Typst.
    pub site: Arc<str>,
    /// The page itself: `page()` in Typst.
    pub page: Arc<str>,
    /// All pages: `pages()` in Typst. Shared by all pages.
    pub index: Arc<str>,
    /// The page's language (`tr`, `en-US`): the default of `text.lang` and
    /// `text.region`. Typst's own default (`en`) if missing.
    pub lang: Option<String>,
    /// The item the page is made from, if it is made from data: `item()` in
    /// Typst. JSON that can have dates ([`DATE_KEY`]).
    pub item: Option<Arc<str>>,
}

impl Default for SiteData {
    fn default() -> Self {
        Self {
            site: "{}".into(),
            page: "{}".into(),
            index: "{\"pages\": [], \"collections\": {}, \"taxonomies\": {}}".into(),
            lang: None,
            item: None,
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
        if let Some(source) = self.generated.as_ref().filter(|_| id == self.main) {
            return Ok(source.clone());
        }
        self.accessed.lock().expect("not poisoned").insert(id);
        self.env.files.source(id)
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        match self.data_file(id) {
            Some(bytes) => Ok(bytes),
            None => {
                self.accessed.lock().expect("not poisoned").insert(id);
                self.env.files.file(id)
            }
        }
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.env.fonts.font(index)
    }

    fn today(&self, offset: Option<Duration>) -> Option<Datetime> {
        self.used_today.store(true, Ordering::Relaxed);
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
    fn typeset_packages_are_built_in_and_cannot_be_overridden() {
        let dir = tempfile::tempdir().unwrap();
        let pkg = dir.path().join("vendor/packages/typeset/web/0.1.0");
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
        let lib = world.source(file("@typeset/web:0.1.0", "lib.typ")).unwrap();
        assert!(lib.text().contains("#let class("));
        assert!(matches!(
            world.file(file("@typeset/web:9.9.9", "lib.typ")),
            Err(FileError::Package(PackageError::NotFound(_)))
        ));
        assert!(matches!(
            world.file(file("@typeset/web:0.1.0", "missing.typ")),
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
