//! The `typeset` command-line tool.
//!
//! Exit codes: 0 success, 1 compilation failed, 2 usage or setup error.

mod admin;
mod clean;
mod dev;
mod doctor;
mod highlight_css;
mod info;
mod new;
mod npm_cmd;
mod preview;
mod render;
mod report;
mod site_cmd;
mod theme_author;
mod theme_cmd;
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
    /// Open the admin panel: the site's pages, files and settings in the
    /// web browser, with a live preview.
    // Hidden until the panel is finished (phase 19).
    #[command(hide = true)]
    Admin(admin::AdminArgs),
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
    /// Install, list and remove themes (`themes/`, `typeset.lock`).
    #[command(subcommand)]
    Theme(ThemeCommand),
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
    /// Remove the output folder (`dist/`) and the cache (`.typeset/`).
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

/// `theme`: the site's themes.
#[derive(Debug, Subcommand)]
enum ThemeCommand {
    /// Install a theme into `themes/` from git, a folder or a `.tar.gz`.
    Add(theme_cmd::AddArgs),
    /// List the installed themes, their versions and where they came from.
    List(theme_cmd::ListArgs),
    /// Remove an installed theme.
    Remove(theme_cmd::RemoveArgs),
    /// Install a new version of a theme, after showing what changes.
    Upgrade(theme_cmd::UpgradeArgs),
    /// Copy a theme's file into the site, to change it there.
    Eject(theme_cmd::EjectArgs),
    /// Create a new theme to start from.
    New(theme_author::NewArgs),
    /// Check a theme before publishing it: its settings, templates and
    /// words, and a sample site built with it.
    Check(theme_author::CheckArgs),
    /// Show a theme's settings, as a table for its README or as JSON.
    Info(theme_author::InfoArgs),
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
    let cli = Cli::parse();
    match cli.command {
        Command::Create(args) => new::create(&args),
        Command::Dev(args) => dev::run(&args),
        Command::Admin(args) => admin::run(&args),
        Command::Build(args) => site_cmd::build(&args),
        Command::Check(args) => site_cmd::check(&args),
        Command::Preview(args) => preview::run(&args),
        Command::New(NewCommand::Page(args)) => new::new_page(&args),
        Command::New(NewCommand::Collection(args)) => new::new_collection(&args),
        Command::Theme(ThemeCommand::Add(args)) => theme_cmd::add(&args),
        Command::Theme(ThemeCommand::List(args)) => theme_cmd::list(&args),
        Command::Theme(ThemeCommand::Remove(args)) => theme_cmd::remove(&args),
        Command::Theme(ThemeCommand::Upgrade(args)) => theme_cmd::upgrade(&args),
        Command::Theme(ThemeCommand::Eject(args)) => theme_cmd::eject(&args),
        Command::Theme(ThemeCommand::New(args)) => theme_author::new(&args),
        Command::Theme(ThemeCommand::Check(args)) => theme_author::check(&args),
        Command::Theme(ThemeCommand::Info(args)) => theme_author::info(&args),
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
