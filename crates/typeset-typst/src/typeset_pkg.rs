//! The built-in `@typeset` packages, served from the binary.
//!
//! The `@typeset` namespace is reserved: these packages are never looked up on disk or online, so they
//! always match the `typeset` that compiles the page.

use typst_library::diag::{FileError, FileResult, PackageError};
use typst_library::foundations::Bytes;
use typst_syntax::VirtualPath;
use typst_syntax::package::PackageSpec;

/// The namespace of the built-in packages.
pub(crate) const NAMESPACE: &str = "typeset";

/// Whether `namespace` is that of the built-in packages.
pub(crate) fn is_built_in(namespace: &str) -> bool {
    namespace == NAMESPACE
}

/// `(name, version, path, contents)` of every built-in file.
const FILES: &[(&str, &str, &str, &str)] = &[
    (
        "web",
        "0.1.0",
        "typst.toml",
        include_str!("typeset_pkg/web/0.1.0/typst.toml"),
    ),
    (
        "web",
        "0.1.0",
        "lib.typ",
        include_str!("typeset_pkg/web/0.1.0/lib.typ"),
    ),
    (
        "web",
        "0.1.0",
        "og.typ",
        include_str!("typeset_pkg/web/0.1.0/og.typ"),
    ),
];

/// `@typeset/web:0.1.0`, whose files include the built-in Open Graph
/// template.
pub(crate) fn web_spec() -> PackageSpec {
    "@typeset/web:0.1.0".parse().expect("a valid package spec")
}

/// The version of the theme packages (`@typeset/theme:0.1.0`).
pub(crate) const THEME_VERSION: &str = "0.1.0";

/// The folder (relative to the site root) a theme package is served from,
/// if `spec` names one: `@typeset/theme` or `@typeset/theme-<name>`.
/// `themes` are [`crate::EnvironmentOptions::theme_packages`].
pub(crate) fn theme_package<'a>(
    spec: &PackageSpec,
    themes: &'a [(String, std::path::PathBuf)],
) -> FileResult<Option<&'a std::path::Path>> {
    let name = spec.name.as_str();
    if name != "theme" && !name.starts_with("theme-") {
        return Ok(None);
    }
    let Some((_, dir)) = themes.iter().find(|(n, _)| n == name) else {
        let message = if name == "theme" {
            "the site's theme has no Typst helpers: a theme gives them in `typst/lib.typ`"
                .to_owned()
        } else {
            format!(
                "there is no theme `{}` with Typst helpers (`typst/lib.typ`) among the site's theme \
                 and the themes it extends",
                &name["theme-".len()..]
            )
        };
        return Err(FileError::Other(Some(message.into())));
    };
    if spec.version.to_string() != THEME_VERSION {
        return Err(FileError::Other(Some(
            format!(
                "theme packages have the version {THEME_VERSION}: `@typeset/{name}:{THEME_VERSION}`"
            )
            .into(),
        )));
    }
    Ok(Some(dir))
}

/// The site's data file (relative to the site root) a path of `@typeset/web`
/// stands for, if one does: `data/files/org/units.toml`.
pub(crate) fn data_file<'a>(
    spec: &PackageSpec,
    vpath: &VirtualPath,
    files: &'a [crate::world::DataFile],
) -> Option<&'a std::path::Path> {
    if spec.name != "web" {
        return None;
    }
    let path = vpath.get_without_slash().strip_prefix("data/files/")?;
    files
        .iter()
        .find(|file| {
            path.strip_prefix(file.name.as_str())
                .and_then(|rest| rest.strip_prefix('.'))
                == Some(file.extension.as_str())
        })
        .map(|file| file.path.as_path())
}

/// The `typst.toml` of a theme package.
pub(crate) fn theme_manifest(spec: &PackageSpec) -> Bytes {
    Bytes::from_string(format!(
        "[package]\nname = \"{}\"\nversion = \"{THEME_VERSION}\"\nentrypoint = \"lib.typ\"\n",
        spec.name
    ))
}

/// A path with `/` separators, from the root.
pub(crate) fn slash(path: &std::path::Path) -> String {
    format!("/{}", path.to_string_lossy().replace('\\', "/"))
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
