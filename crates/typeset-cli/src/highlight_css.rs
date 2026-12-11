//! `typeset util highlight-css`: print the stylesheet for highlighted code.

use std::io::Write;
use std::process::ExitCode;

use crate::report;

#[derive(Debug, clap::Args)]
pub(crate) struct HighlightCssArgs {
    /// Color theme for light mode.
    #[arg(long, default_value = "InspiredGitHub")]
    light: String,

    /// Color theme for dark mode (used when the visitor's system prefers it).
    #[arg(long, default_value = "OneHalfDark", conflicts_with = "light_only")]
    dark: String,

    /// Only print the light theme.
    #[arg(long)]
    light_only: bool,

    /// List the available themes instead.
    #[arg(long)]
    list: bool,
}

pub(crate) fn run(args: &HighlightCssArgs) -> ExitCode {
    let output = if args.list {
        typeset_typst::highlight_themes().join("\n") + "\n"
    } else {
        let dark = (!args.light_only).then_some(args.dark.as_str());
        match typeset_typst::highlight_css(&args.light, dark) {
            Some(css) => css,
            None => {
                return report::setup_error(
                    "unknown theme; see `typeset util highlight-css --list` for the available ones",
                );
            }
        }
    };
    // A closed pipe (e.g. `| head`) is not an error worth reporting.
    let _ = std::io::stdout().lock().write_all(output.as_bytes());
    ExitCode::SUCCESS
}
