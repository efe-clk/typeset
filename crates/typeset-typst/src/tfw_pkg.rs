//! The built-in `@typeset` packages, served from the binary.
//!
//! The `@typeset` namespace, and its old name `@tfw` (until 0.6), are
//! reserved: these packages are never looked up on disk or online, so they
//! always match the `typeset` that compiles the page.

use typst_library::diag::{FileError, FileResult, PackageError};
use typst_library::foundations::Bytes;
use typst_syntax::VirtualPath;
use typst_syntax::package::PackageSpec;

/// The namespace of the built-in packages.
pub(crate) const NAMESPACE: &str = "typeset";

/// The old name of [`NAMESPACE`]: it still works, with a warning (until 0.6).
pub(crate) const OLD_NAMESPACE: &str = "tfw";

/// Whether `namespace` is that of the built-in packages.
pub(crate) fn is_built_in(namespace: &str) -> bool {
    namespace == NAMESPACE || namespace == OLD_NAMESPACE
}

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

/// `@typeset/web:0.1.0`, whose files include the built-in Open Graph
/// template.
pub(crate) fn web_spec() -> PackageSpec {
    "@typeset/web:0.1.0".parse().expect("a valid package spec")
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
