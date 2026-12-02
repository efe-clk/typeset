//! `tfw check`: compile every page of a site and report problems, without
//! writing anything.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use tfw_site::config::Override;
use tfw_site::site::Exclusion;
use tfw_site::{LoadOptions, Site, SiteOptions};

use crate::{EXIT_FAILED, report};

#[derive(Debug, clap::Args)]
pub(crate) struct CheckArgs {
    /// The site folder (with `site.toml`). Defaults to the current directory.
    #[arg(long)]
    root: Option<PathBuf>,

    /// Configuration profile: `[env.<name>]` in `site.toml`.
    /// Defaults to `TFW_ENV`, then `production`.
    #[arg(long)]
    env: Option<String>,

    /// Never download packages.
    #[arg(long)]
    offline: bool,

    /// Also use fonts installed on this system (makes output machine-dependent).
    #[arg(long)]
    system_fonts: bool,

    /// Include drafts (`draft: true`).
    #[arg(long)]
    drafts: bool,

    /// Include pages dated in the future.
    #[arg(long)]
    future: bool,

    /// How many pages to compile at once. Defaults to the number of CPU cores.
    #[arg(long, short)]
    jobs: Option<usize>,
}

pub(crate) fn run(args: &CheckArgs) -> ExitCode {
    let root = match crate::root(args.root.as_ref()) {
        Ok(root) => root,
        Err(message) => return report::setup_error(&message),
    };
    let now = match crate::source_date_epoch() {
        Ok(now) => now,
        Err(message) => return report::setup_error(&message),
    };
    if args.jobs == Some(0) {
        return report::setup_error("--jobs must be at least 1");
    }
    let options = SiteOptions {
        config: LoadOptions {
            profile: args.env.clone(),
            default_profile: "production".into(),
            vars: std::env::vars().collect(),
            overrides: [
                (args.drafts, "--drafts", "build.drafts"),
                (args.future, "--future", "build.future"),
            ]
            .into_iter()
            .filter(|(set, ..)| *set)
            .map(|(_, option, key)| Override::new(option, key, true))
            .collect(),
        },
        offline: args.offline,
        system_fonts: args.system_fonts,
        now,
        jobs: args.jobs,
    };
    let site = match Site::load(&root, &options) {
        Ok(site) => site,
        Err(err) => return report::setup_error(&err.to_string()),
    };

    let compilation = site.compile();
    let rendering = site.render(&compilation);
    report::diagnostics(&compilation.warnings);
    report::diagnostics(&compilation.errors);
    report::diagnostics(&rendering.errors);
    let errors = compilation.errors.len() + rendering.errors.len();
    let mut summary = format!(
        "checked {} pages: {errors} errors, {} warnings",
        site.content.pages.len(),
        compilation.warnings.len()
    );
    let count = |reason| {
        compilation
            .excluded
            .iter()
            .filter(|page| page.reason == reason)
            .count()
    };
    let (drafts, future) = (count(Exclusion::Draft), count(Exclusion::Future));
    if drafts + future > 0 {
        summary +=
            &format!("; left out: {drafts} drafts (--drafts), {future} future pages (--future)");
    }
    summary.push('\n');
    let _ = anstream::stderr().lock().write_all(summary.as_bytes());
    if errors == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(EXIT_FAILED)
    }
}
