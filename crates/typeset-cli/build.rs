//! Records the target the binary is built for, for `typeset info`.
//!
//! Cargo also sets this variable for the programs it runs (`cargo test`),
//! so it must not start with `TFW_` (or later `TYPESET_`): those are read as
//! `site.toml` settings.

fn main() {
    let target = std::env::var("TARGET").unwrap_or_default();
    println!("cargo:rustc-env=CLI_BUILD_TARGET={target}");
}
