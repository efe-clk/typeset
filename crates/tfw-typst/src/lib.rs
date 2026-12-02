//! Typst integration.
//!
//! This is the only crate allowed to depend on `typst-*` crates. No Typst type
//! may appear in its public API, so a Typst upgrade only affects this crate.

mod convert;
mod diag;
mod engine;
mod frontmatter;
mod highlight;
mod packages;
mod routines;
mod rules;
mod sandbox;
mod tfw_pkg;
mod world;

pub use diag::{
    Asset, Compiled, Dependency, Diagnostic, Page, Severity, SourceLocation, content_hash,
};
pub use highlight::{highlight_css, highlight_themes};
pub use packages::PackageOptions;
pub use world::{Environment, EnvironmentError, EnvironmentOptions, SiteData};
