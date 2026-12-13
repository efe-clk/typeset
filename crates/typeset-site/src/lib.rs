//! Site engine.
//!
//! Loads `site.toml`, discovers content, assigns URLs, builds the site index,
//! orchestrates the two-pass build and writes the output directory.

mod a11y;
pub mod aliases;
pub mod build;
pub mod builtin_themes;
pub mod cache;
pub mod collections;
pub mod config;
pub(crate) mod content_schema;
mod data;
pub mod data_files;
pub mod discover;
pub mod external;
pub mod feeds;
pub mod from_data;
pub mod hooks;
pub mod i18n;
pub mod install;
pub(crate) mod islands;
mod links;
pub mod lock;
pub mod math;
pub mod menus;
pub mod meta;
pub mod new_page;
pub mod og;
pub mod output;
pub mod passes;
pub mod pdf;
pub mod problems;
pub mod queries;
pub mod relations;
pub mod render;
pub mod reuse;
pub mod route;
pub mod schema;
pub mod search;
mod seo;
pub mod site;
pub mod sitemap;
pub mod taxonomies;
pub mod templates;
pub mod theme;
pub mod theme_check;
pub mod theme_info;
pub mod translations;
pub mod upgrade;
pub mod vendor;
pub mod weights;

pub use config::{Config, ConfigError, LoadOptions};
pub use render::{RenderedPage, Rendering};
pub use site::{Compilation, LoadError, Site, SiteOptions};
/// npm packages for the site's scripts (`typeset install`, `typeset add`).
pub use typeset_assets::npm;
