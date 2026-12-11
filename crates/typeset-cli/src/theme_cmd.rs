//! `typeset theme add`, `typeset theme list`, `typeset theme remove`.

use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use typeset_site::install::{self, Installed};
use typeset_site::lock::{self, LOCK_FILE, Lock};
use typeset_site::npm::Npm;
use typeset_site::templates::THEMES_DIR;

use crate::{EXIT_FAILED, report};

#[derive(Debug, clap::Args)]
pub(crate) struct AddArgs {
    /// Where the theme is: a git address (`https://…`, `git@…`, `file://…`,
    /// with `#<tag, branch or commit>`), a folder, or a `.tar.gz` file or
    /// address.
    source: String,

    /// Answer yes to every question: use the theme for the site and add the
    /// npm packages it needs.
    #[arg(long, short = 'y')]
    yes: bool,

    /// The site folder (with `site.toml`). Defaults to the current directory.
    #[arg(long)]
    root: Option<PathBuf>,
}

#[derive(Debug, clap::Args)]
pub(crate) struct ListArgs {
    /// The site folder (with `site.toml`). Defaults to the current directory.
    #[arg(long)]
    root: Option<PathBuf>,
}

#[derive(Debug, clap::Args)]
pub(crate) struct RemoveArgs {
    /// The theme's name.
    name: String,

    /// Remove it even if the site or another theme uses it, without asking.
    #[arg(long, short = 'y')]
    yes: bool,

    /// The site folder (with `site.toml`). Defaults to the current directory.
    #[arg(long)]
    root: Option<PathBuf>,
}

pub(crate) fn add(args: &AddArgs) -> ExitCode {
    let (root, cwd) = match roots(args.root.as_ref()) {
        Ok(roots) => roots,
        Err(message) => return report::setup_error(&message),
    };
    match install::install(&root, &args.source, &cwd) {
        Ok(installed) => match after_install(&root, &installed, args.yes) {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => failed(&message),
        },
        Err(message) => failed(&message),
    }
}

/// Tells what was installed, then offers to use the theme and to add its
/// npm packages. Also used by `typeset create --theme`.
pub(crate) fn after_install(root: &Path, installed: &Installed, yes: bool) -> Result<(), String> {
    let name = &installed.name;
    say(&format!(
        "installed the theme `{name}` {} into {THEMES_DIR}/{name}/ and {LOCK_FILE}",
        installed.version
    ));
    if let Some(parent) = &installed.missing_parent {
        say(&format!(
            "warning: `{name}` extends the theme `{parent}`, which is not installed; install it \
             too with `typeset theme add <its address>`"
        ));
    }
    if install::site_theme(root).as_deref() != Some(name.as_str()) {
        if ask(
            yes,
            &format!("use `{name}` for the site (`theme = \"{name}\"` in site.toml)?"),
        ) {
            install::set_site_theme(root, name)?;
            say(&format!("the site now uses the theme `{name}`"));
        } else {
            say(&format!(
                "to use it, write `theme = \"{name}\"` in site.toml"
            ));
        }
    }
    if !installed.missing_npm.is_empty() {
        let packages = installed.missing_npm.join(" ");
        say(&format!(
            "the theme's scripts use npm packages the site does not have: {packages}"
        ));
        if ask(yes, "add them to package.json and install them?") {
            Npm::new(root, true).add(&installed.missing_npm, false)?;
            say("added and installed them");
        } else {
            say(&format!("to add them: typeset add {packages}"));
        }
    }
    Ok(())
}

pub(crate) fn list(args: &ListArgs) -> ExitCode {
    let root = match crate::root(args.root.as_ref()) {
        Ok(root) => root,
        Err(message) => return report::setup_error(&message),
    };
    let lock = match Lock::read_or_default(&root) {
        Ok(lock) => lock,
        Err(message) => return failed(&message),
    };
    let site_theme = install::site_theme(&root);
    let installed = install::installed_manifests(&root);
    let mut rows = Vec::new();
    for (name, manifest) in &installed {
        let version = manifest
            .as_ref()
            .map_or_else(|| "-".to_owned(), |manifest| manifest.version.to_string());
        let (source, state) = match lock.get(name) {
            Some(locked) => {
                let hash = lock::tree_hash(&root.join(THEMES_DIR).join(name));
                let state = if hash.as_deref().ok() == Some(locked.hash.as_str()) {
                    ""
                } else {
                    "changed by hand"
                };
                (lock::source_with_ref(locked), state)
            }
            None => (format!("local (not in {LOCK_FILE})"), ""),
        };
        let used = if site_theme.as_deref() == Some(name.as_str()) {
            "in use"
        } else {
            ""
        };
        rows.push([
            name.clone(),
            version,
            source,
            used.to_owned(),
            state.to_owned(),
        ]);
    }
    for locked in &lock.themes {
        if !installed.iter().any(|(name, _)| *name == locked.name) {
            rows.push([
                locked.name.clone(),
                locked.version.clone(),
                lock::source_with_ref(locked),
                String::new(),
                format!("missing from {THEMES_DIR}/"),
            ]);
        }
    }
    let mut text = String::new();
    if rows.is_empty() {
        text += &format!("no themes in {THEMES_DIR}/\n");
    } else {
        let widths: Vec<usize> = (0..5)
            .map(|column| rows.iter().map(|row| row[column].len()).max().unwrap_or(0))
            .collect();
        for row in &rows {
            let line: Vec<String> = row
                .iter()
                .zip(&widths)
                .map(|(cell, width)| format!("{cell:<width$}"))
                .collect();
            text += line.join("  ").trim_end();
            text.push('\n');
        }
    }
    let _ = anstream::stdout().lock().write_all(text.as_bytes());
    ExitCode::SUCCESS
}

pub(crate) fn remove(args: &RemoveArgs) -> ExitCode {
    let root = match crate::root(args.root.as_ref()) {
        Ok(root) => root,
        Err(message) => return report::setup_error(&message),
    };
    let users = install::users(&root, &args.name);
    if !users.is_empty() {
        let question = format!(
            "the theme `{}` is used by {}; remove it anyway?",
            args.name,
            users.join(" and ")
        );
        if !ask(args.yes, &question) {
            return failed(&format!(
                "the theme `{}` is in use; nothing was removed (`--yes` removes it anyway)",
                args.name
            ));
        }
    }
    if let Err(message) = install::remove(&root, &args.name) {
        return failed(&message);
    }
    say(&format!("removed the theme `{}`", args.name));
    if install::site_theme(&root).as_deref() == Some(args.name.as_str()) {
        say("site.toml still names it: choose another theme there before building");
    }
    ExitCode::SUCCESS
}

/// The site folder and the current directory.
fn roots(root: Option<&PathBuf>) -> Result<(PathBuf, PathBuf), String> {
    let cwd = crate::root(None)?;
    let root = crate::root(root)?;
    Ok((root, cwd))
}

/// Asks a yes/no question on the terminal; no without one, yes with `yes`.
fn ask(yes: bool, question: &str) -> bool {
    if yes {
        return true;
    }
    let stdin = std::io::stdin();
    if !stdin.is_terminal() {
        return false;
    }
    let _ = write!(anstream::stderr().lock(), "{question} [y/N] ");
    let mut answer = String::new();
    if stdin.lock().read_line(&mut answer).is_err() {
        return false;
    }
    matches!(answer.trim(), "y" | "Y" | "yes" | "e" | "E" | "evet")
}

/// A message for the user, on stderr.
fn say(message: &str) {
    let _ = writeln!(anstream::stderr().lock(), "{message}");
}

fn failed(message: &str) -> ExitCode {
    report::diagnostics(&[typeset_typst::Diagnostic::error(message.to_owned())]);
    ExitCode::from(EXIT_FAILED)
}
