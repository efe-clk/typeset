//! The `tfw` command-line tool.
//!
//! Exit codes: 0 success, 1 compilation failed, 2 usage or setup error.

mod render;
mod report;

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
    /// Compile one Typst file and print its HTML body (for checking a page).
    Render(render::RenderArgs),
}

/// Compilation failed; diagnostics were already reported.
pub(crate) const EXIT_FAILED: u8 = 1;
/// Wrong usage or the environment could not be set up.
pub(crate) const EXIT_SETUP: u8 = 2;

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Render(args) => render::run(&args),
    }
}
