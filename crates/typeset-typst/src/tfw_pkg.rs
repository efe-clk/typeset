//! The built-in `@tfw` packages, served from the binary.
//!
//! The `@tfw` namespace is reserved: these packages are never looked up on
//! disk or online, so they always match the `tfw` that compiles the page.

use typst_library::diag::{FileError, FileResult, PackageError};
use typst_library::foundations::Bytes;
use typst_syntax::VirtualPath;
use typst_syntax::package::PackageSpec;

/// The namespace of the built-in packages.
pub(crate) const NAMESPACE: &str = "tfw";

/// `(name, version, path, contents)` of every built-in file.
const FILES: &[(&str, &str, &str, &str)] = &[
    (
        "web",
        "0.1.0",
        "typst.toml",
        include_str!("tfw_pkg/web/0.1.0/typst.toml"),
    ),
    (
        "web",
        "0.1.0",
        "lib.typ",
        include_str!("tfw_pkg/web/0.1.0/lib.typ"),
    ),
    (
        "web",
        "0.1.0",
        "og.typ",
        include_str!("tfw_pkg/web/0.1.0/og.typ"),
    ),
];

/// `@tfw/web:0.1.0`, whose files include the built-in Open Graph template.
pub(crate) fn web_spec() -> PackageSpec {
    "@tfw/web:0.1.0".parse().expect("a valid package spec")
}

/// Loads a file of a built-in package.
pub(crate) fn load(spec: &PackageSpec, vpath: &VirtualPath) -> FileResult<Bytes> {
    let version = spec.version.to_string();
    let mut package = FILES
        .iter()
        .filter(|(name, v, ..)| *name == spec.name.as_str() && *v == version)
        .peekable();
    if package.peek().is_none() {
        return Err(FileError::Package(PackageError::NotFound(spec.clone())));
    }
    package
        .find(|(.., path, _)| *path == vpath.get_without_slash())
        .map(|(.., contents)| Bytes::from_string(*contents))
        .ok_or_else(|| FileError::NotFound(vpath.get_without_slash().into()))
}
