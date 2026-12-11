//! The `tfw` command-line tool.
//!
//! Exit codes: 0 success, 1 compilation failed, 2 usage or setup error.

mod clean;
mod dev;
mod doctor;
mod highlight_css;
mod new;
mod npm_cmd;
mod render;
mod report;
mod site_cmd;
mod vendor;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

/// Build static websites from Typst documents.
#[derive(Debug, Parser)]
#[command(name = "tfw", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Build the site into the output folder (`dist/`).
    Build(site_cmd::BuildArgs),
    /// Compile every page of the site and report problems, without writing anything.
    Check(site_cmd::CheckArgs),
    /// Remove the output folder (`dist/`) and the cache (`.tfw/`).
    Clean(clean::CleanArgs),
    /// Serve the site locally and rebuild it whenever a file changes.
    Dev(dev::DevArgs),
    /// Check the site, its fonts, packages and cache, without compiling pages.
    Doctor(doctor::DoctorArgs),
    /// Install the npm packages of `package.json` for the site's scripts
    /// (writes `package-lock.json`; no Node.js needed).
    Install(npm_cmd::InstallArgs),
    /// Add npm packages to `package.json` and install them.
    Add(npm_cmd::AddArgs),
    /// Remove npm packages from `package.json` and `node_modules/`.
    Remove(npm_cmd::RemoveArgs),
    /// Create a new site.
    New(new::NewArgs),
    /// Create a new page (or with --collection, a collection) in a site.
    NewPage(new::NewPageArgs),
    /// Compile one Typst file and print its HTML body (for checking a page).
    Render(render::RenderArgs),
    /// Print the stylesheet for highlighted code (light and dark themes).
    HighlightCss(highlight_css::HighlightCssArgs),
    /// Copy the packages the site uses into `vendor/packages/`, for builds
    /// without network access.
    Vendor(vendor::VendorArgs),
}

/// Compilation failed; diagnostics were already reported.
pub(crate) const EXIT_FAILED: u8 = 1;
/// Wrong usage or the environment could not be set up.
pub(crate) const EXIT_SETUP: u8 = 2;

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Build(args) => site_cmd::build(&args),
        Command::Check(args) => site_cmd::check(&args),
        Command::Clean(args) => clean::run(&args),
        Command::Dev(args) => dev::run(&args),
        Command::Doctor(args) => doctor::run(&args),
        Command::Install(args) => npm_cmd::install(&args),
        Command::Add(args) => npm_cmd::add(&args),
        Command::Remove(args) => npm_cmd::remove(&args),
        Command::New(args) => new::new_site(&args),
        Command::NewPage(args) => new::new_page(&args),
        Command::Render(args) => render::run(&args),
        Command::HighlightCss(args) => highlight_css::run(&args),
        Command::Vendor(args) => vendor::run(&args),
    }
}

/// The given root folder, or the current directory.
pub(crate) fn root(root: Option<&PathBuf>) -> Result<PathBuf, String> {
    match root {
        Some(root) => Ok(root.clone()),
        None => {
            std::env::current_dir().map_err(|err| format!("cannot read current directory: {err}"))
        }
    }
}

/// Reads `SOURCE_DATE_EPOCH` (reproducible builds), if set.
pub(crate) fn source_date_epoch() -> Result<Option<i64>, String> {
    match std::env::var("SOURCE_DATE_EPOCH") {
        Ok(value) => value
            .parse()
            .map(Some)
            .map_err(|_| format!("SOURCE_DATE_EPOCH must be a Unix timestamp, got `{value}`")),
        Err(_) => Ok(None),
    }
}
