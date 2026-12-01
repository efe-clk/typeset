//! `tfw render`: compile one file and print its HTML.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use tfw_typst::{Environment, EnvironmentOptions};

use crate::{EXIT_FAILED, report};

#[derive(Debug, clap::Args)]
pub(crate) struct RenderArgs {
    /// The Typst file to compile.
    file: PathBuf,

    /// Project root; Typst code cannot read files outside of it.
    /// Defaults to the current directory.
    #[arg(long)]
    root: Option<PathBuf>,

    /// Never download packages.
    #[arg(long)]
    offline: bool,

    /// Also use fonts installed on this system (makes output machine-dependent).
    #[arg(long)]
    system_fonts: bool,
}

pub(crate) fn run(args: &RenderArgs) -> ExitCode {
    let root = match &args.root {
        Some(root) => root.clone(),
        None => match std::env::current_dir() {
            Ok(dir) => dir,
            Err(err) => {
                return report::setup_error(&format!("cannot read current directory: {err}"));
            }
        },
    };

    let mut options = EnvironmentOptions::new(&root);
    options.system_fonts = args.system_fonts;
    options.packages.online = !args.offline;
    match source_date_epoch() {
        Ok(now) => options.now = now,
        Err(message) => return report::setup_error(&message),
    }

    let env = match Environment::new(&options) {
        Ok(env) => env,
        Err(err) => return report::setup_error(&err.to_string()),
    };

    // A relative path is relative to where the command runs, not to the root.
    let file = std::path::absolute(&args.file).unwrap_or_else(|_| args.file.clone());
    let compiled = env.compile_page(&file);

    report::diagnostics(&compiled.warnings);
    match compiled.output {
        Ok(page) => {
            let html = tfw_html::serialize(&page.body);
            // A closed pipe (e.g. `| head`) is not an error worth reporting.
            let _ = writeln!(std::io::stdout().lock(), "{html}");
            ExitCode::SUCCESS
        }
        Err(errors) => {
            report::diagnostics(&errors);
            ExitCode::from(EXIT_FAILED)
        }
    }
}

/// Reads `SOURCE_DATE_EPOCH` (reproducible builds), if set.
fn source_date_epoch() -> Result<Option<i64>, String> {
    match std::env::var("SOURCE_DATE_EPOCH") {
        Ok(value) => value
            .parse()
            .map(Some)
            .map_err(|_| format!("SOURCE_DATE_EPOCH must be a Unix timestamp, got `{value}`")),
        Err(_) => Ok(None),
    }
}
