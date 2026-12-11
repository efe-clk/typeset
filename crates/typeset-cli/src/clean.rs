//! `typeset clean`: removes the built site and the cache.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use typeset_site::output::{DEFAULT_OUT_DIR, WORK_DIR};

use crate::report;

#[derive(Debug, clap::Args)]
pub(crate) struct CleanArgs {
    /// The site folder (with `site.toml`). Defaults to the current directory.
    #[arg(long)]
    root: Option<PathBuf>,

    /// The output folder, relative to the site folder.
    #[arg(long, default_value = DEFAULT_OUT_DIR)]
    out: PathBuf,
}

pub(crate) fn run(args: &CleanArgs) -> ExitCode {
    let root = match crate::root(args.root.as_ref()) {
        Ok(root) => root,
        Err(message) => return report::setup_error(&message),
    };
    match typeset_site::output::clean(&root, &args.out) {
        Ok(removed) => {
            let message = if removed.is_empty() {
                format!(
                    "nothing to clean: no `{}` or `{WORK_DIR}`\n",
                    args.out.display()
                )
            } else {
                let names: Vec<String> = removed
                    .iter()
                    .map(|path| {
                        path.strip_prefix(&root)
                            .unwrap_or(path)
                            .display()
                            .to_string()
                    })
                    .collect();
                format!("removed {}\n", names.join(", "))
            };
            let _ = anstream::stderr().lock().write_all(message.as_bytes());
            ExitCode::SUCCESS
        }
        Err(message) => report::setup_error(&message),
    }
}
