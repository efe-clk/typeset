//! Human-readable diagnostics on stderr.
//!
//! ```text
//! error: expected expression
//!  --> content/a.typ:2:9
//!   |
//! 2 | #let x =
//!   |         ^
//!   = hint: ...
//! ```

use std::io::Write;
use std::process::ExitCode;

use anstyle::{AnsiColor, Style};
use typeset_typst::{Diagnostic, Severity};

use crate::EXIT_SETUP;

const ERROR: Style = AnsiColor::Red.on_default().bold();
const WARNING: Style = AnsiColor::Yellow.on_default().bold();
const GUTTER: Style = AnsiColor::Blue.on_default().bold();
const BOLD: Style = Style::new().bold();

/// Prints diagnostics to stderr.
pub(crate) fn diagnostics(diags: &[Diagnostic]) {
    let mut err = anstream::stderr().lock();
    for diag in diags {
        let _ = err.write_all(format(diag).as_bytes());
    }
}

/// Prints one warning that has no place in a file.
pub(crate) fn warning(message: &str) {
    diagnostics(&[Diagnostic::warning(message)]);
}

/// Reports a setup problem and returns the matching exit code.
pub(crate) fn setup_error(message: &str) -> ExitCode {
    diagnostics(&[Diagnostic::error(message)]);
    ExitCode::from(EXIT_SETUP)
}

/// Formats one diagnostic, with ANSI styles (stripped by `anstream` when
/// stderr is not a terminal or `NO_COLOR` is set).
fn format(diag: &Diagnostic) -> String {
    let (label, style) = match diag.severity {
        Severity::Error => ("error", ERROR),
        Severity::Warning => ("warning", WARNING),
    };
    let mut out = format!("{style}{label}{style:#}{BOLD}: {}{BOLD:#}\n", diag.message);

    if let Some(loc) = &diag.location {
        let number = loc.line.to_string();
        let pad = " ".repeat(number.len());
        out += &format!(
            "{pad}{GUTTER}-->{GUTTER:#} {}:{}:{}\n",
            loc.file, loc.line, loc.column
        );
        out += &format!("{pad} {GUTTER}|{GUTTER:#}\n");
        out += &format!("{GUTTER}{number} |{GUTTER:#} {}\n", loc.line_text);
        let indent: String = loc
            .line_text
            .chars()
            .take(loc.column - 1)
            .map(|c| if c == '\t' { '\t' } else { ' ' })
            .collect();
        let marker = "^".repeat(loc.length);
        out += &format!("{pad} {GUTTER}|{GUTTER:#} {indent}{style}{marker}{style:#}\n");
    }
    for hint in &diag.hints {
        out += &format!("  {GUTTER}={GUTTER:#} {BOLD}hint{BOLD:#}: {hint}\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use typeset_typst::SourceLocation;

    use super::*;

    fn plain(diag: &Diagnostic) -> String {
        let styled = format(diag);
        let mut out = Vec::new();
        let mut stream = anstream::StripStream::new(&mut out);
        stream.write_all(styled.as_bytes()).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn formats_located_error_with_marker() {
        let diag = Diagnostic {
            severity: Severity::Error,
            message: "expected expression".into(),
            hints: vec!["try adding a value".into()],
            location: Some(SourceLocation {
                file: "content/a.typ".into(),
                line: 12,
                column: 9,
                line_text: "#let x = ".into(),
                length: 1,
            }),
        };
        assert_eq!(
            plain(&diag),
            "error: expected expression\n  --> content/a.typ:12:9\n   |\n12 | #let x = \n   |         ^\n  = hint: try adding a value\n"
        );
    }

    #[test]
    fn formats_error_without_location() {
        assert_eq!(plain(&Diagnostic::error("boom")), "error: boom\n");
    }
}
