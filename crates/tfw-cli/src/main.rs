//! The `tfw` command-line tool.

use clap::Parser;

/// Build static websites from Typst documents.
#[derive(Debug, Parser)]
#[command(name = "tfw", version)]
struct Cli {}

fn main() {
    let _cli = Cli::parse();
}
