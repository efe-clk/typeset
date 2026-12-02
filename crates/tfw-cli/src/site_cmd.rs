//! `tfw check` and `tfw build`: compile, render and check a whole site; the
//! build also writes it.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use tfw_site::config::Override;
use tfw_site::output::DEFAULT_OUT_DIR;
use tfw_site::site::Exclusion;
use tfw_site::{LoadOptions, Site, SiteOptions};

use crate::{EXIT_FAILED, report};

/// Options shared by `tfw check` and `tfw build`.
#[derive(Debug, clap::Args)]
pub(crate) struct SiteArgs {
    /// The site folder (with `site.toml`). Defaults to the current directory.
    #[arg(long)]
    root: Option<PathBuf>,

    /// Configuration profile: `[env.<name>]` in `site.toml`.
    /// Defaults to `TFW_ENV`, then `production`.
    #[arg(long)]
    env: Option<String>,

    /// Include drafts (`draft: true`).
    #[arg(long)]
    drafts: bool,

    /// Include pages dated in the future.
    #[arg(long)]
    future: bool,

    /// Publish at this URL instead of `base_url` from `site.toml`.
    #[arg(long)]
    base_url: Option<String>,

    /// Never download packages.
    #[arg(long)]
    offline: bool,

    /// Also use fonts installed on this system (makes output machine-dependent).
    #[arg(long)]
    system_fonts: bool,

    /// How many pages to compile at once. Defaults to the number of CPU cores.
    #[arg(long, short)]
    jobs: Option<usize>,

    /// Compile every page, without the page cache in `.tfw/cache/`.
    #[arg(long)]
    no_cache: bool,
}

#[derive(Debug, clap::Args)]
pub(crate) struct BuildArgs {
    #[command(flatten)]
    site: SiteArgs,

    /// The output folder, relative to the site folder.
    #[arg(long, default_value = DEFAULT_OUT_DIR)]
    out: PathBuf,
}

/// `tfw check`.
pub(crate) fn check(args: &SiteArgs) -> ExitCode {
    run(args, None)
}

/// `tfw build`.
pub(crate) fn build(args: &BuildArgs) -> ExitCode {
    run(&args.site, Some(&args.out))
}

/// The site folder and how to load the site, from the options.
pub(crate) fn site_options(
    args: &SiteArgs,
    default_profile: &str,
) -> Result<(PathBuf, SiteOptions), String> {
    let root = crate::root(args.root.as_ref())?;
    let now = crate::source_date_epoch()?;
    if args.jobs == Some(0) {
        return Err("--jobs must be at least 1".into());
    }
    let mut overrides = Vec::new();
    if args.drafts {
        overrides.push(Override::new("--drafts", "build.drafts", true));
    }
    if args.future {
        overrides.push(Override::new("--future", "build.future", true));
    }
    if let Some(base_url) = &args.base_url {
        overrides.push(Override::new("--base-url", "base_url", base_url.as_str()));
    }
    let options = SiteOptions {
        config: LoadOptions {
            profile: args.env.clone(),
            default_profile: default_profile.into(),
            vars: std::env::vars().collect(),
            overrides,
        },
        offline: args.offline,
        system_fonts: args.system_fonts,
        now,
        jobs: args.jobs,
        cache: !args.no_cache,
    };
    Ok((root, options))
}

/// Whether `--base-url` was given.
pub(crate) fn has_base_url(args: &SiteArgs) -> bool {
    args.base_url.is_some()
}

fn run(args: &SiteArgs, out: Option<&PathBuf>) -> ExitCode {
    let started = Instant::now();
    let (root, options) = match site_options(args, "production") {
        Ok(found) => found,
        Err(message) => return report::setup_error(&message),
    };
    let site = match Site::load(&root, &options) {
        Ok(site) => site,
        Err(err) => return report::setup_error(&err.to_string()),
    };

    let build = site.build();
    report::diagnostics(&build.warnings);
    report::diagnostics(&build.errors);
    let errors = &build.errors;
    let output = &build.output;

    let mut summary = format!(
        "{} {} pages: {} errors, {} warnings",
        if out.is_some() { "built" } else { "checked" },
        site.content.pages.len(),
        errors.len(),
        build.warnings.len()
    );
    let count = |reason| {
        build
            .excluded
            .iter()
            .filter(|page| page.reason == reason)
            .count()
    };
    if build.cached > 0 {
        summary += &format!(" ({} from the cache)", build.cached);
    }
    let (drafts, future) = (count(Exclusion::Draft), count(Exclusion::Future));
    if drafts + future > 0 {
        summary +=
            &format!("; left out: {drafts} drafts (--drafts), {future} future pages (--future)");
    }

    let mut code = if errors.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(EXIT_FAILED)
    };
    if let (Some(out), Some(output), true) = (out, output, errors.is_empty()) {
        match output.write(&site, out) {
            Ok(()) => {
                summary += &format!(
                    "; wrote {} files to {} in {:.1} s",
                    output.files.len(),
                    out.display(),
                    started.elapsed().as_secs_f64()
                );
            }
            Err(message) => {
                report::diagnostics(&[tfw_typst::Diagnostic::error(message)]);
                code = ExitCode::from(EXIT_FAILED);
            }
        }
    } else if out.is_some() {
        summary += "; nothing was written";
    }
    summary.push('\n');
    let _ = anstream::stderr().lock().write_all(summary.as_bytes());
    code
}
