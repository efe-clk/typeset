//! Typst integration.
//!
//! This is the only crate allowed to depend on `typst-*` crates. No Typst type
//! may appear in its public API, so a Typst upgrade only affects this crate.

mod convert;
mod diag;
mod engine;
mod packages;
mod routines;
mod rules;
mod sandbox;
mod world;

pub use diag::{Asset, Compiled, Diagnostic, Page, Severity, SourceLocation};
pub use packages::PackageOptions;
pub use world::{Environment, EnvironmentError, EnvironmentOptions};
