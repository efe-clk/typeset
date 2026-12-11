//! Package resolution.
//!
//! Lookup order for `@namespace/name:version`:
//! 1. each configured package directory, in order (by default the project's
//!    `vendor/packages`, then the user's Typst data directory for `@local`),
//! 2. the download cache,
//! 3. Typst Universe (only `@preview`, only when online), downloaded into the
//!    cache.

use std::any::Any;
use std::collections::BTreeMap;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use ecow::eco_format;
use typst_kit::downloader::Downloader;
use typst_kit::packages::{FsPackages, UniversePackages};
use typst_library::diag::{PackageError, PackageResult};
use typst_syntax::package::PackageSpec;

use crate::sandbox::SandboxRoot;

/// Where packages are looked up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageOptions {
    /// Directories laid out as `<namespace>/<name>/<version>/`, searched in order.
    pub dirs: Vec<PathBuf>,
    /// Download cache directory, same layout. `None` disables caching and downloads.
    pub cache: Option<PathBuf>,
    /// Whether missing `@preview` packages may be downloaded.
    pub online: bool,
}

impl PackageOptions {
    /// The standard setup for a project: `vendor/packages` inside the project,
    /// the user's Typst data directory, the user's Typst cache, online.
    pub fn standard(project_root: &Path) -> Self {
        let mut dirs = vec![project_root.join("vendor").join("packages")];
        dirs.extend(FsPackages::system_data().map(|p| p.path().to_owned()));
        Self {
            dirs,
            cache: FsPackages::system_cache().map(|p| p.path().to_owned()),
            online: true,
        }
    }
}

/// A package pages used, for `typeset vendor`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct UsedPackage {
    pub namespace: String,
    pub name: String,
    pub version: String,
    /// Where it was found on disk.
    pub path: PathBuf,
}

impl UsedPackage {
    /// `@namespace/name:version`.
    pub fn spec(&self) -> String {
        format!("@{}/{}:{}", self.namespace, self.name, self.version)
    }
}

/// Resolves package specs to sandboxed package roots.
pub(crate) struct Packages {
    dirs: Vec<FsPackages>,
    cache: Option<FsPackages>,
    universe: Option<UniversePackages>,
    /// Every package found so far, by spec.
    used: Mutex<BTreeMap<String, UsedPackage>>,
}

impl Packages {
    pub(crate) fn new(options: &PackageOptions) -> Self {
        Self {
            dirs: options.dirs.iter().map(FsPackages::new).collect(),
            cache: options.cache.as_ref().map(FsPackages::new),
            universe: options
                .online
                .then(|| UniversePackages::new(HttpDownloader::new())),
            used: Mutex::new(BTreeMap::new()),
        }
    }

    /// Every package found so far, in spec order.
    pub(crate) fn used(&self) -> Vec<UsedPackage> {
        self.used
            .lock()
            .expect("not poisoned")
            .values()
            .cloned()
            .collect()
    }

    /// Finds or downloads a package and returns its root; remembers it.
    pub(crate) fn obtain(&self, spec: &PackageSpec) -> PackageResult<SandboxRoot> {
        let root = self.find(spec)?;
        self.used
            .lock()
            .expect("not poisoned")
            .entry(spec.to_string())
            .or_insert_with(|| UsedPackage {
                namespace: spec.namespace.to_string(),
                name: spec.name.to_string(),
                version: spec.version.to_string(),
                path: root.path().to_owned(),
            });
        Ok(root)
    }

    fn find(&self, spec: &PackageSpec) -> PackageResult<SandboxRoot> {
        for dir in &self.dirs {
            if let Some(root) = dir.obtain(spec) {
                return sandbox(root.path());
            }
        }

        let Some(cache) = &self.cache else {
            return Err(PackageError::NotFound(spec.clone()));
        };
        if let Some(root) = cache.obtain(spec) {
            return sandbox(root.path());
        }

        if let Some(universe) = &self.universe
            && spec.namespace == UniversePackages::NAMESPACE
        {
            let mut archive = universe.package(spec)?;
            cache.store(spec, |dir| {
                archive
                    .unpack(dir)
                    .map_err(|err| PackageError::MalformedArchive(Some(eco_format!("{err}"))))
            })?;
            if let Some(root) = cache.obtain(spec) {
                return sandbox(root.path());
            }
        }

        Err(PackageError::NotFound(spec.clone()))
    }
}

fn sandbox(path: &Path) -> PackageResult<SandboxRoot> {
    SandboxRoot::new(path).map_err(|err| PackageError::Other(Some(eco_format!("{err}"))))
}

/// HTTPS downloader based on `ureq` with rustls and bundled root certificates.
///
/// Replaces `typst_kit::downloader::SystemDownloader`, which needs the
/// system's OpenSSL. Proxy settings are taken from the usual environment
/// variables by `ureq`.
struct HttpDownloader {
    agent: ureq::Agent,
}

impl HttpDownloader {
    fn new() -> Self {
        let agent = ureq::Agent::config_builder()
            .user_agent(concat!("typeset/", env!("CARGO_PKG_VERSION")))
            .timeout_global(Some(Duration::from_secs(120)))
            .build()
            .into();
        Self { agent }
    }
}

impl Downloader for HttpDownloader {
    fn stream(&self, _: &dyn Any, url: &str) -> io::Result<(Option<usize>, Box<dyn Read>)> {
        let response = self.agent.get(url).call().map_err(|err| match err {
            ureq::Error::StatusCode(404) => io::Error::new(io::ErrorKind::NotFound, err),
            err => io::Error::other(err),
        })?;
        let len = response
            .body()
            .content_length()
            .and_then(|n| usize::try_from(n).ok());
        Ok((len, Box::new(response.into_body().into_reader())))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn spec(s: &str) -> PackageSpec {
        s.parse().unwrap()
    }

    fn offline(dirs: Vec<PathBuf>, cache: Option<PathBuf>) -> Packages {
        Packages::new(&PackageOptions {
            dirs,
            cache,
            online: false,
        })
    }

    fn make_package(base: &Path, spec: &str) {
        let dir = base.join(spec.trim_start_matches('@').replace(':', "/"));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("lib.typ"), "#let x = 1").unwrap();
    }

    #[test]
    fn finds_package_in_first_matching_dir() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        make_package(b.path(), "@preview/foo:0.1.0");
        let packages = offline(vec![a.path().into(), b.path().into()], None);
        let root = packages.obtain(&spec("@preview/foo:0.1.0")).unwrap();
        assert!(root.path().ends_with("preview/foo/0.1.0"));
        let used = packages.used();
        assert_eq!(used.len(), 1);
        assert_eq!(used[0].spec(), "@preview/foo:0.1.0");
        assert_eq!(used[0].path, root.path());
    }

    #[test]
    fn earlier_dir_wins() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        make_package(a.path(), "@preview/foo:0.1.0");
        make_package(b.path(), "@preview/foo:0.1.0");
        let packages = offline(vec![a.path().into(), b.path().into()], None);
        let root = packages.obtain(&spec("@preview/foo:0.1.0")).unwrap();
        assert!(root.path().starts_with(fs::canonicalize(a.path()).unwrap()));
    }

    #[test]
    fn falls_back_to_cache() {
        let cache = tempfile::tempdir().unwrap();
        make_package(cache.path(), "@preview/bar:1.0.0");
        let packages = offline(vec![], Some(cache.path().into()));
        assert!(packages.obtain(&spec("@preview/bar:1.0.0")).is_ok());
    }

    #[test]
    fn missing_package_offline_is_not_found() {
        let cache = tempfile::tempdir().unwrap();
        let packages = offline(vec![], Some(cache.path().into()));
        assert!(matches!(
            packages.obtain(&spec("@preview/nope:0.1.0")),
            Err(PackageError::NotFound(_))
        ));
    }

    /// Hits the network; run with `cargo test -- --ignored`.
    #[test]
    #[ignore = "needs network access"]
    fn downloads_from_universe_into_cache() {
        let cache = tempfile::tempdir().unwrap();
        let packages = Packages::new(&PackageOptions {
            dirs: vec![],
            cache: Some(cache.path().into()),
            online: true,
        });
        let root = packages.obtain(&spec("@preview/example:0.1.0")).unwrap();
        assert!(root.path().join("typst.toml").exists());
    }
}
