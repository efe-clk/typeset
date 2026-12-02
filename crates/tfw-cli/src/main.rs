//! The `tfw` command-line tool.
//!
//! Exit codes: 0 success, 1 compilation failed, 2 usage or setup error.

mod check;
mod highlight_css;
mod render;
mod report;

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
    /// Compile every page of the site and report problems, without writing anything.
    Check(check::CheckArgs),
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
        Command::Check(args) => check::run(&args),
        Command::Render(args) => render::run(&args),
        Command::HighlightCss(args) => highlight_css::run(&args),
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
