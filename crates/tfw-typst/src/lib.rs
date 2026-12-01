//! Typst integration.
//!
//! This is the only crate allowed to depend on `typst-*` crates. No Typst type
//! may appear in its public API, so a Typst upgrade only affects this crate.

mod packages;
mod routines;
mod sandbox;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "PageWorld is used by the compiler added in step 1.4"
    )
)]
mod world;

pub use packages::PackageOptions;
pub use world::{Environment, EnvironmentError, EnvironmentOptions};
