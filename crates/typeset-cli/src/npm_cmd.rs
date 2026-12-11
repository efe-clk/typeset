//! `typeset install`, `typeset add`, `typeset remove`: npm packages for the site's
//! scripts, without Node.js.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use typeset_site::npm::{LOCKFILE, MODULES, Npm, Summary};

use crate::{EXIT_FAILED, report};

#[derive(Debug, clap::Args)]
pub(crate) struct InstallArgs {
    /// The site folder (with `package.json`). Defaults to the current directory.
    #[arg(long)]
    root: Option<PathBuf>,

    /// Never download: install only what is already in the cache.
    #[arg(long)]
    offline: bool,
}

#[derive(Debug, clap::Args)]
pub(crate) struct AddArgs {
    /// Packages: `name`, `name@^1.2`, `@scope/name@latest`. Without a version,
    /// the latest one, as `^<version>`.
    #[arg(required = true)]
    packages: Vec<String>,

    /// Add them to `devDependencies` (types, tools) instead of `dependencies`.
    #[arg(long, short = 'D')]
    dev: bool,

    /// The site folder (with `package.json`). Defaults to the current directory.
    #[arg(long)]
    root: Option<PathBuf>,
}

#[derive(Debug, clap::Args)]
pub(crate) struct RemoveArgs {
    /// Package names.
    #[arg(required = true)]
    packages: Vec<String>,

    /// The site folder (with `package.json`). Defaults to the current directory.
    #[arg(long)]
    root: Option<PathBuf>,
}

pub(crate) fn install(args: &InstallArgs) -> ExitCode {
    run(args.root.as_ref(), !args.offline, Npm::install)
}

pub(crate) fn add(args: &AddArgs) -> ExitCode {
    run(args.root.as_ref(), true, |npm| {
        npm.add(&args.packages, args.dev)
    })
}

pub(crate) fn remove(args: &RemoveArgs) -> ExitCode {
    run(args.root.as_ref(), true, |npm| npm.remove(&args.packages))
}

fn run(
    root: Option<&PathBuf>,
    online: bool,
    command: impl FnOnce(&Npm) -> Result<Summary, String>,
) -> ExitCode {
    let root = match crate::root(root) {
        Ok(root) => root,
        Err(message) => return report::setup_error(&message),
    };
    match command(&Npm::new(root, online)) {
        Ok(summary) => {
            let _ = anstream::stderr()
                .lock()
                .write_all(describe(&summary).as_bytes());
            ExitCode::SUCCESS
        }
        Err(message) => {
            report::diagnostics(&[typeset_typst::Diagnostic::error(message)]);
            ExitCode::from(EXIT_FAILED)
        }
    }
}

fn describe(summary: &Summary) -> String {
    let count = |n: usize| {
        if n == 1 {
            "1 package".to_owned()
        } else {
            format!("{n} packages")
        }
    };
    let mut text = String::new();
    if !summary.installed.is_empty() {
        text += &format!(
            "installed {} into {MODULES}/: {}\n",
            count(summary.installed.len()),
            summary.installed.join(", ")
        );
    }
    if !summary.removed.is_empty() {
        text += &format!(
            "removed {}: {}\n",
            count(summary.removed.len()),
            summary.removed.join(", ")
        );
    }
    if text.is_empty() {
        text += &format!("{} up to date with {LOCKFILE}\n", count(summary.unchanged));
    }
    text
}
