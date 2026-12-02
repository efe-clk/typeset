//! Site engine.
//!
//! Loads `site.toml`, discovers content, assigns URLs, builds the site index,
//! orchestrates the two-pass build and writes the output directory.

pub mod config;
pub mod discover;
pub mod route;

pub use config::{Config, ConfigError, LoadOptions};
