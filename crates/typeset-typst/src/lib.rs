//! Typst integration.
//!
//! This is the only crate allowed to depend on `typst-*` crates. No Typst type
//! may appear in its public API, so a Typst upgrade only affects this crate.

mod collation;
mod convert;
mod diag;
mod edit;
mod engine;
mod field;
mod frontmatter;
mod guard;
mod highlight;
mod image;
mod island;
mod packages;
mod pdf;
mod routines;
mod rules;
mod sandbox;
mod typeset_pkg;
mod world;

pub use collation::Collation;
pub use convert::{DATA_ID_PREFIX, MISSING_ALT, SCRIPT_ATTR, script_json};
pub use diag::{
    Asset, Compiled, Dependency, Diagnostic, Page, Severity, SourceLocation, content_hash,
};
pub use edit::{
    image_path, replace_strings, set_frontmatter, set_image_alt, string_literal, string_locations,
};
pub use field::{frontmatter_location, frontmatter_string, markup_error};
pub use guard::catch_panic;
pub use highlight::{highlight_css, highlight_themes};
pub use image::{OG_HEIGHT, OG_WIDTH, PIXELS_PER_POINT, Rendered};
pub use island::{ISLAND_ATTR, Island, check_load, check_margin, check_script};
pub use packages::{PackageOptions, UsedPackage};
pub use pdf::PdfRequest;
/// The Typst version typeset compiles with (the pinned `typst-*` crates).
pub const TYPST_VERSION: &str = "0.15.1";

/// The frontmatter fields the site engine reads and checks; other fields
/// are free.
pub fn frontmatter_fields() -> impl Iterator<Item = &'static str> {
    frontmatter::FIELDS.iter().map(|(name, _)| *name)
}

/// What the known frontmatter field `name` must contain.
pub fn frontmatter_kind(name: &str) -> Option<FrontmatterKind> {
    frontmatter::FIELDS
        .iter()
        .find(|(field, _)| *field == name)
        .map(|(_, kind)| *kind)
}

pub use frontmatter::Kind as FrontmatterKind;
pub use world::{
    DATA_LIST, DATE_KEY, DataFile, Environment, EnvironmentError, EnvironmentOptions, FontSummary,
    MathOutput, SiteData,
};

#[cfg(test)]
mod tests {
    #[test]
    fn typst_version_matches_the_pinned_crates() {
        let manifest = include_str!("../../../Cargo.toml");
        let pin = format!("typst-library = \"={}\"", super::TYPST_VERSION);
        assert!(manifest.contains(&pin), "update TYPST_VERSION");
    }
}
