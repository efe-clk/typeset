//! The `typeset` command-line tool.
//!
//! Exit codes: 0 success, 1 compilation failed, 2 usage or setup error.

mod clean;
mod dev;
mod doctor;
mod highlight_css;
mod info;
mod legacy;
mod new;
mod npm_cmd;
mod preview;
mod render;
mod report;
mod site_cmd;
mod vendor;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

/// Build static websites from Typst documents.
#[derive(Debug, Parser)]
#[command(name = "typeset", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

/// The commands, in the order `--help` lists them: the site's life cycle,
/// content, packages, upkeep, then tools.
#[derive(Debug, Subcommand)]
enum Command {
    /// Create a new site.
    Create(new::CreateArgs),
    /// Serve the site locally and rebuild it whenever a file changes.
    Dev(dev::DevArgs),
    /// Build the site into the output folder (`dist/`).
    Build(site_cmd::BuildArgs),
    /// Compile every page of the site and report problems, without writing anything.
    Check(site_cmd::CheckArgs),
    /// Serve the built site (`dist/`) as it is deployed: redirects and 404
    /// pages like the Caddy server.
    Preview(preview::PreviewArgs),
    /// Create a new page or collection in a site.
    #[command(subcommand)]
    New(NewCommand),
    /// Add npm packages to `package.json` and install them.
    Add(npm_cmd::AddArgs),
    /// Remove npm packages from `package.json` and `node_modules/`.
    Remove(npm_cmd::RemoveArgs),
    /// Install the npm packages of `package.json` for the site's scripts
    /// (writes `package-lock.json`; no Node.js needed).
    Install(npm_cmd::InstallArgs),
    /// Copy the packages the site uses into `vendor/packages/`, for builds
    /// without network access.
    Vendor(vendor::VendorArgs),
    /// Show the versions of typeset, Typst, TypeScript and rolldown, the target
    /// and the cache folders.
    Info(info::InfoArgs),
    /// Check the site, its fonts, packages and cache, without compiling pages.
    Doctor(doctor::DoctorArgs),
    /// Remove the output folder (`dist/`) and the cache (`.tfw/`).
    Clean(clean::CleanArgs),
    /// Tools for checking pages and making theme files.
    #[command(subcommand)]
    Util(UtilCommand),
}

/// `new`: content in an existing site.
#[derive(Debug, Subcommand)]
enum NewCommand {
    /// Create a new page (as a draft).
    Page(new::NewPageArgs),
    /// Create a new collection: a folder with `_collection.toml` and its
    /// list page `index.typ`.
    Collection(new::NewCollectionArgs),
}

/// `util`: tools.
#[derive(Debug, Subcommand)]
enum UtilCommand {
    /// Compile one Typst file and print its HTML body (for checking a page).
    Render(render::RenderArgs),
    /// Print the stylesheet for highlighted code (light and dark themes).
    HighlightCss(highlight_css::HighlightCssArgs),
}

/// Compilation failed; diagnostics were already reported.
pub(crate) const EXIT_FAILED: u8 = 1;
/// Wrong usage or the environment could not be set up.
pub(crate) const EXIT_SETUP: u8 = 2;

fn main() -> ExitCode {
    let (args, warnings) = legacy::rewrite(std::env::args_os().collect());
    let env_warning =
        legacy::env_warning(std::env::vars_os().filter_map(|(name, _)| name.into_string().ok()));
    for warning in warnings.iter().chain(&env_warning) {
        report::warning(warning);
    }
    let cli = Cli::parse_from(args);
    match cli.command {
        Command::Create(args) => new::create(&args),
        Command::Dev(args) => dev::run(&args),
        Command::Build(args) => site_cmd::build(&args),
        Command::Check(args) => site_cmd::check(&args),
        Command::Preview(args) => preview::run(&args),
        Command::New(NewCommand::Page(args)) => new::new_page(&args),
        Command::New(NewCommand::Collection(args)) => new::new_collection(&args),
        Command::Add(args) => npm_cmd::add(&args),
        Command::Remove(args) => npm_cmd::remove(&args),
        Command::Install(args) => npm_cmd::install(&args),
        Command::Vendor(args) => vendor::run(&args),
        Command::Info(args) => info::run(&args),
        Command::Doctor(args) => doctor::run(&args),
        Command::Clean(args) => clean::run(&args),
        Command::Util(UtilCommand::Render(args)) => render::run(&args),
        Command::Util(UtilCommand::HighlightCss(args)) => highlight_css::run(&args),
    }
}

/// The given root folder, or the current directory. A site's old working
/// folder `.tfw/` is renamed to `.typeset/` here, on the first command that
/// uses the site (until 0.6).
pub(crate) fn root(root: Option<&PathBuf>) -> Result<PathBuf, String> {
    let root = match root {
        Some(root) => root.clone(),
        None => std::env::current_dir()
            .map_err(|err| format!("cannot read current directory: {err}"))?,
    };
    if typeset_site::output::migrate_work_dir(&root)? {
        report::warning("renamed the cache folder `.tfw/` to `.typeset/`, its new name");
    }
    for warning in legacy::site_warnings(&root) {
        report::warning(&warning);
    }
    Ok(root)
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
