//! Site engine.
//!
//! Loads `site.toml`, discovers content, assigns URLs, builds the site index,
//! orchestrates the two-pass build and writes the output directory.

pub mod collections;
pub mod config;
mod data;
pub mod discover;
mod links;
pub mod meta;
pub mod route;
pub mod site;
pub mod templates;

pub use config::{Config, ConfigError, LoadOptions};
pub use site::{Compilation, LoadError, RenderedPage, Rendering, Site, SiteOptions};
