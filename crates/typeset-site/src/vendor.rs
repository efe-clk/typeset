//! `typeset vendor`: copying the packages a site uses into `vendor/packages/`,
//! so that it builds without network access (in Docker, for example).
//!
//! - Every page is compiled, drafts and future pages included, without the
//!   page cache (a cached page opens no package). Packages that packages
//!   import are found the same way.
//! - Each package is copied from where Typst found it (the download cache,
//!   the user's `@local` packages) to `vendor/packages/<namespace>/<name>/
//!   <version>/`. Packages already there are left alone; nothing is ever
//!   deleted. A package is copied to a temporary folder first and then
//!   renamed, so an interrupted copy leaves nothing half-written.
//! - Vendored packages no page uses any more are reported, not removed.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use typeset_typst::Diagnostic;

use crate::site::Site;

/// Where vendored packages live, relative to the site root.
pub const VENDOR_DIR: &str = "vendor/packages";

/// What [`Site::vendor`] did.
#[derive(Debug, Default)]
pub struct VendorReport {
    /// Packages copied now, as `@namespace/name:version`.
    pub copied: Vec<String>,
    /// Packages pages use that were vendored already.
    pub present: Vec<String>,
    /// Vendored packages no page uses.
    pub unused: Vec<String>,
    /// Compilation errors and copy failures. Packages found before an error
    /// are copied anyway.
    pub errors: Vec<Diagnostic>,
}

impl Site {
    /// Copies every package the site's pages use into `vendor/packages/`.
    /// The site must be loaded without the page cache.
    pub fn vendor(&self) -> VendorReport {
        let mut report = VendorReport::default();
        if self.use_cache {
            report.errors.push(Diagnostic::error(
                "vendoring needs every page compiled; load the site without the page cache",
            ));
            return report;
        }
        let compilation = self.compile();
        report.errors.extend(compilation.errors);
        let vendor = self.root.join(VENDOR_DIR);
        let vendor_real = fs::canonicalize(&vendor).ok();
        let used = self.env.used_packages();
        for package in &used {
            let spec = package.spec();
            let target = vendor
                .join(&package.namespace)
                .join(&package.name)
                .join(&package.version);
            let vendored = vendor_real
                .as_deref()
                .is_some_and(|dir| package.path.starts_with(dir));
            if vendored || target.exists() {
                report.present.push(spec);
                continue;
            }
            match copy_package(&package.path, &target) {
                Ok(()) => report.copied.push(spec),
                Err(err) => report.errors.push(Diagnostic::error(format!(
                    "cannot copy {spec} from `{}` to `{}`: {err}",
                    package.path.display(),
                    target.display()
                ))),
            }
        }
        let used: Vec<String> = used.iter().map(|package| package.spec()).collect();
        report.unused = vendored_packages(&vendor)
            .into_iter()
            .filter(|spec| !used.contains(spec))
            .collect();
        report
    }
}

/// Copies a package folder to `target` through a temporary sibling folder.
fn copy_package(source: &Path, target: &Path) -> io::Result<()> {
    let parent = target.parent().expect("the target is inside vendor/");
    fs::create_dir_all(parent)?;
    let name = target
        .file_name()
        .expect("the target has a name")
        .to_string_lossy();
    let temporary = parent.join(format!(".{name}.typeset-partial"));
    if temporary.exists() {
        fs::remove_dir_all(&temporary)?;
    }
    if let Err(err) = copy_dir(source, &temporary) {
        let _ = fs::remove_dir_all(&temporary);
        return Err(err);
    }
    fs::rename(&temporary, target)
}

/// Copies files and folders; symbolic links are followed.
fn copy_dir(source: &Path, target: &Path) -> io::Result<()> {
    fs::create_dir(target)?;
    let mut entries: Vec<PathBuf> = fs::read_dir(source)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<io::Result<_>>()?;
    entries.sort();
    for path in entries {
        let to = target.join(path.file_name().expect("entries have names"));
        if fs::metadata(&path)?.is_dir() {
            copy_dir(&path, &to)?;
        } else {
            fs::copy(&path, &to)?;
        }
    }
    Ok(())
}

/// The packages in a vendor folder, as `@namespace/name:version`, sorted.
fn vendored_packages(vendor: &Path) -> Vec<String> {
    let names = |dir: &Path| -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.path().is_dir())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| !name.starts_with('.'))
            .collect();
        names.sort();
        names
    };
    let mut specs = Vec::new();
    for namespace in names(vendor) {
        for name in names(&vendor.join(&namespace)) {
            for version in names(&vendor.join(&namespace).join(&name)) {
                specs.push(format!("@{namespace}/{name}:{version}"));
            }
        }
    }
    specs
}
