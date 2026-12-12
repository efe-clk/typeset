//! Public, Typst-independent results and diagnostics.

use typst_library::World;
use typst_library::WorldExt;
use typst_library::diag::{Severity as TypstSeverity, SourceDiagnostic};
use typst_syntax::{DiagSpan, Source, VirtualRoot};

/// The outcome of compiling one page.
#[derive(Debug)]
pub struct Compiled {
    /// The page, or the errors that prevented it.
    pub output: Result<Page, Vec<Diagnostic>>,
    /// Warnings, also present when compilation failed.
    pub warnings: Vec<Diagnostic>,
    /// The files the page read; only filled when compilation succeeded.
    pub dependencies: Vec<Dependency>,
    /// Whether the page read the site settings (`site` of `@typeset/web`).
    pub read_site: bool,
    /// Whether the page asked for the current date; its result can change
    /// without any file changing.
    pub used_today: bool,
    /// Whether the page used data about the site's pages (`page()` or
    /// `pages()` of `@typeset/web`). Such a page has to be compiled again once
    /// the site index is complete.
    pub read_index: bool,
}

/// A compiled page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// The page content as HTML nodes.
    pub body: Vec<typeset_html::Node>,
    /// Files the page refers to (images), each once.
    pub assets: Vec<Asset>,
    /// The fields of `#metadata((..))<frontmatter>`, in the order written;
    /// empty if the page has none. Known fields are type-checked: strings
    /// (content becomes plain text), dates as ISO 8601 (`2026-12-01`), and
    /// `tags`, `categories` and `aliases` always as arrays. A known field set
    /// to `none` is left out.
    pub frontmatter: serde_json::Map<String, serde_json::Value>,
    /// The page's `island()` calls; the placeholders in `body` refer to them
    /// by index ([`crate::ISLAND_ATTR`]).
    pub islands: Vec<crate::Island>,
}

/// A file a page refers to, such as an image.
///
/// The HTML refers to it by [`Asset::src`], a root-relative path: the file's
/// path in the project (`/content/news/photo.jpg`), in a package
/// (`/_typeset/packages/preview/name/1.0.0/logo.svg`) or, for generated data,
/// `/_typeset/generated/<hash>.<ext>`. The site engine decides where it is
/// published and rewrites references if needed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    /// The `src` used in the HTML.
    pub src: String,
    /// The file contents.
    pub data: std::sync::Arc<[u8]>,
}

/// A file a page read while compiling.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Dependency {
    /// Where the file is on disk.
    pub path: std::path::PathBuf,
    /// [`content_hash`] of what was read.
    pub hash: String,
}

/// A hash of file contents, to see whether a file changed (BLAKE3, hex).
pub fn content_hash(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// How severe a diagnostic is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Compilation failed.
    Error,
    /// Compilation succeeded, but something deserves attention.
    Warning,
}

/// An error or warning, with its position in the source if known.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Diagnostic {
    /// Error or warning.
    pub severity: Severity,
    /// What went wrong.
    pub message: String,
    /// Suggestions for fixing it.
    pub hints: Vec<String>,
    /// Where it happened, if it can be attributed to a source position.
    pub location: Option<SourceLocation>,
}

impl Diagnostic {
    /// An error without a source position.
    pub fn error(message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Error,
            message: message.into(),
            hints: vec![],
            location: None,
        }
    }

    /// A warning without a source position.
    pub fn warning(message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Warning,
            ..Self::error(message)
        }
    }
}

/// A position in a source file.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct SourceLocation {
    /// The file: a path relative to the project root such as `content/a.typ`,
    /// or `@preview/name:1.0.0/lib.typ` for package files.
    pub file: String,
    /// 1-based line.
    pub line: usize,
    /// 1-based column, in characters.
    pub column: usize,
    /// The text of that line, without the line break.
    pub line_text: String,
    /// How many characters of the line the problem spans (at least 1).
    pub length: usize,
}

/// Converts Typst diagnostics into ours.
pub(crate) fn convert(
    world: &dyn World,
    diags: impl IntoIterator<Item = SourceDiagnostic>,
) -> Vec<Diagnostic> {
    diags
        .into_iter()
        .map(|diag| Diagnostic {
            severity: match diag.severity {
                TypstSeverity::Error => Severity::Error,
                TypstSeverity::Warning => Severity::Warning,
            },
            message: diag.message.to_string(),
            hints: diag.hints.iter().map(|hint| hint.v.to_string()).collect(),
            location: locate(world, diag.span),
        })
        .collect()
}

/// Where `span` is, if it is in a file.
pub(crate) fn locate(world: &dyn World, span: DiagSpan) -> Option<SourceLocation> {
    let id = span.id()?;
    let range = world.range(span)?;
    let source = world.source(id).ok()?;
    let path = id.vpath().get_without_slash();
    let file = match id.root() {
        VirtualRoot::Project => path.to_owned(),
        VirtualRoot::Package(spec) => format!("{spec}/{path}"),
    };
    location(&source, range, file)
}

/// The bytes `range` of `source`, as a place in the file `file`.
pub(crate) fn location(
    source: &Source,
    range: std::ops::Range<usize>,
    file: String,
) -> Option<SourceLocation> {
    let lines = source.lines();
    let (line, column) = lines.byte_to_line_column(range.start)?;
    let line_range = lines.line_to_range(line)?;
    let line_text = source.text()[line_range.clone()].trim_end_matches(['\n', '\r']);
    let end = range.end.min(line_range.start + line_text.len());
    let length = source
        .text()
        .get(range.start..end)
        .map_or(1, |s| s.chars().count().max(1));
    Some(SourceLocation {
        file,
        line: line + 1,
        column: column + 1,
        line_text: line_text.to_owned(),
        length,
    })
}
