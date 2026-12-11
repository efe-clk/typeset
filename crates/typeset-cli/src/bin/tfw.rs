//! `tfw`, the old name of `typeset`: runs the `typeset` next to it (or the
//! one on `PATH`) with the same arguments, after a warning on stderr. Kept
//! for one minor version (removed in 0.6).

use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let sibling = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join("typeset")))
        .filter(|path| path.is_file());
    let typeset = sibling.unwrap_or_else(|| PathBuf::from("typeset"));
    let mut stderr = std::io::stderr();
    let _ = writeln!(
        stderr,
        "warning: `tfw` was renamed to `typeset`; the old name stops working in 0.6"
    );
    // `exec` only returns on failure.
    let err = Command::new(&typeset)
        .args(std::env::args_os().skip(1))
        .exec();
    let _ = writeln!(stderr, "error: cannot run `{}`: {err}", typeset.display());
    ExitCode::from(2)
}
