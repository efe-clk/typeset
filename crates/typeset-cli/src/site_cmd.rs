//! `typeset check` and `typeset build`: compile, render and check a whole site; the
//! build also writes it.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use typeset_site::config::Override;
use typeset_site::external::ExternalOptions;
use typeset_site::output::DEFAULT_OUT_DIR;
use typeset_site::site::Exclusion;
use typeset_site::weights::{PageWeight, kilobytes};
use typeset_site::{LoadOptions, Site, SiteOptions};

use crate::{EXIT_FAILED, EXIT_SETUP, report};

/// Options shared by `typeset check` and `typeset build`.
#[derive(Debug, clap::Args)]
pub(crate) struct SiteArgs {
    /// The site folder (with `site.toml`). Defaults to the current directory.
    #[arg(long)]
    root: Option<PathBuf>,

    /// Configuration profile: `[env.<name>]` in `site.toml`.
    /// Defaults to `TYPESET_ENV`, then `production` (`development` for `typeset dev`).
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

    /// Compile every page, without the page cache in `.typeset/cache/`.
    #[arg(long)]
    no_cache: bool,

    /// Do not run the build hooks of `[hooks]` in `site.toml`.
    #[arg(long)]
    no_hooks: bool,

    /// Fail on warnings too, not only on errors (for CI).
    #[arg(long)]
    strict: bool,

    /// Show how long each phase and the slowest pages took.
    #[arg(long)]
    timings: bool,

    /// Show how much JavaScript the pages load, gzipped, the heaviest first.
    #[arg(long)]
    report: bool,

    /// How to report: `human` (on stderr) or `json` (one object on stdout).
    #[arg(long, value_enum, default_value_t = Format::Human)]
    format: Format,
}

/// How `typeset check` and `typeset build` report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum Format {
    Human,
    Json,
}

#[derive(Debug, clap::Args)]
pub(crate) struct CheckArgs {
    #[command(flatten)]
    site: SiteArgs,

    /// Also check links to other sites (needs the network; working links
    /// are remembered for a day in `.typeset/cache/`).
    #[arg(long)]
    external: bool,
}

#[derive(Debug, clap::Args)]
pub(crate) struct BuildArgs {
    #[command(flatten)]
    site: SiteArgs,

    /// The output folder, relative to the site folder.
    #[arg(long, default_value = DEFAULT_OUT_DIR)]
    out: PathBuf,
}

/// `typeset check`.
pub(crate) fn check(args: &CheckArgs) -> ExitCode {
    run(&args.site, None, args.external)
}

/// `typeset build`.
pub(crate) fn build(args: &BuildArgs) -> ExitCode {
    run(&args.site, Some(&args.out), false)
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
        dev: false,
        hooks: !args.no_hooks,
        changed: None,
    };
    Ok((root, options))
}

/// Whether `--base-url` was given.
pub(crate) fn has_base_url(args: &SiteArgs) -> bool {
    args.base_url.is_some()
}

fn run(args: &SiteArgs, out: Option<&PathBuf>, external: bool) -> ExitCode {
    let started = Instant::now();
    let json = args.format == Format::Json;
    let setup_error = |message: &str| {
        if json {
            let errors = [typeset_typst::Diagnostic::error(message)];
            print_json(&serde_json::json!({ "status": "setup-error", "errors": errors }));
            ExitCode::from(EXIT_SETUP)
        } else {
            report::setup_error(message)
        }
    };
    if external && args.offline {
        return setup_error("--external needs the network; it cannot be used with --offline");
    }
    let (root, options) = match site_options(args, "production") {
        Ok(found) => found,
        Err(message) => return setup_error(&message),
    };
    let site = match Site::load(&root, &options) {
        Ok(site) => site,
        Err(err) => return setup_error(&err.to_string()),
    };
    let loaded = started.elapsed();

    let mut build = site.build();
    let mut timings = build.timings.phases.clone();
    timings.insert(0, ("load", loaded));
    if external && build.output.is_some() {
        let checking = Instant::now();
        let broken = site.check_external(&build.external_links, &ExternalOptions::default());
        build.warnings.extend(broken);
        timings.push(("external links", checking.elapsed()));
    }
    // With --strict, warnings fail the build like errors.
    let failed = !build.errors.is_empty() || (args.strict && !build.warnings.is_empty());

    let mut written = None;
    if let (Some(out), Some(output), false) = (out, &build.output, failed) {
        let writing = Instant::now();
        match output.write(&site, out) {
            Ok(()) => written = Some(output.files.len()),
            Err(message) => build.errors.push(typeset_typst::Diagnostic::error(message)),
        }
        timings.push(("write", writing.elapsed()));
    }
    let failed = failed || !build.errors.is_empty();
    let total = started.elapsed();
    let weights = if args.report {
        site.script_weights(&build)
    } else {
        Vec::new()
    };

    if json {
        let excluded: Vec<_> = build
            .excluded
            .iter()
            .map(|page| {
                serde_json::json!({
                    "path": slash(&page.path),
                    "reason": match page.reason {
                        Exclusion::Draft => "draft",
                        Exclusion::Future => "future",
                    },
                })
            })
            .collect();
        let mut summary = serde_json::json!({
            "status": if failed { "failed" } else { "ok" },
            "pages": site.content.pages.len(),
            "cached": build.cached,
            "excluded": excluded,
            "errors": build.errors,
            "warnings": build.warnings,
        });
        if let Some(out) = out {
            summary["output"] = serde_json::json!({
                "dir": slash(out),
                "files": written,
            });
        }
        if args.timings {
            summary["timings"] = serde_json::json!({
                "total_ms": millis(total),
                "phases": timings
                    .iter()
                    .map(|(name, time)| serde_json::json!({ "name": name, "ms": millis(*time) }))
                    .collect::<Vec<_>>(),
                "pages": build.timings.pages
                    .iter()
                    .map(|(path, time)| serde_json::json!({ "path": slash(path), "ms": millis(*time) }))
                    .collect::<Vec<_>>(),
            });
        }
        if args.report {
            let pages: Vec<_> = weights.iter().map(weight_json).collect();
            summary["scripts"] = serde_json::json!({ "pages": pages });
        }
        print_json(&summary);
    } else {
        report::diagnostics(&build.warnings);
        report::diagnostics(&build.errors);
        let mut summary = format!(
            "{} {} pages: {} errors, {} warnings",
            if out.is_some() { "built" } else { "checked" },
            site.content.pages.len(),
            build.errors.len(),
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
            summary += &format!(
                "; left out: {drafts} drafts (--drafts), {future} future pages (--future)"
            );
        }
        if args.strict && build.errors.is_empty() && !build.warnings.is_empty() {
            summary += "; warnings fail the build (--strict)";
        }
        match (out, written) {
            (Some(out), Some(files)) => {
                summary += &format!(
                    "; wrote {files} files to {} in {:.1} s",
                    out.display(),
                    total.as_secs_f64()
                );
            }
            (Some(_), None) => summary += "; nothing was written",
            (None, _) => {}
        }
        summary.push('\n');
        if args.timings {
            summary += &timings_table(&timings, &build.timings.pages, total);
        }
        if args.report {
            summary += &weights_table(&weights);
        }
        let _ = anstream::stderr().lock().write_all(summary.as_bytes());
    }
    if failed {
        ExitCode::from(EXIT_FAILED)
    } else {
        ExitCode::SUCCESS
    }
}

/// How many pages `--timings` and `--report` list.
const SLOWEST: usize = 10;

/// The `--timings` report: every phase, then the slowest pages.
fn timings_table(
    phases: &[(&str, Duration)],
    pages: &[(PathBuf, Duration)],
    total: Duration,
) -> String {
    let mut out = String::from("\ntimings:\n");
    let width = phases.iter().map(|(name, _)| name.len()).max().unwrap_or(0);
    for (name, time) in phases {
        out += &format!("  {name:<width$}  {:>8.1} ms\n", ms(*time));
    }
    out += &format!("  {:<width$}  {:>8.1} ms\n", "total", ms(total));
    if !pages.is_empty() {
        out += &format!(
            "\nslowest pages ({} of {}):\n",
            pages.len().min(SLOWEST),
            pages.len()
        );
        for (path, time) in pages.iter().take(SLOWEST) {
            out += &format!("  {:>8.1} ms  {}\n", ms(*time), slash(path));
        }
    }
    out
}

/// The `--report` table: the pages with the most JavaScript.
fn weights_table(pages: &[PageWeight]) -> String {
    if pages.is_empty() {
        return "\nscripts: no page loads any\n".into();
    }
    let mut out = format!(
        "\nscripts, gzipped: heaviest pages ({} of {} with scripts):\n",
        pages.len().min(SLOWEST),
        pages.len()
    );
    for page in pages.iter().take(SLOWEST) {
        let mut notes = Vec::new();
        if page.islands > 0 {
            let plural = if page.islands == 1 { "" } else { "s" };
            notes.push(format!("{} island{plural}", page.islands));
        }
        if page.later > 0 {
            notes.push(format!("{} of it later", kilobytes(page.later)));
        }
        let notes = if notes.is_empty() {
            String::new()
        } else {
            format!("  ({})", notes.join(", "))
        };
        out += &format!("  {:>10}  {}{notes}\n", kilobytes(page.total), page.url);
    }
    out
}

/// A page of the report, for JSON; sizes in bytes.
fn weight_json(page: &PageWeight) -> serde_json::Value {
    serde_json::json!({
        "url": page.url,
        "islands": page.islands,
        "gzip": page.total,
        "gzip_later": page.later,
        "files": page.files
            .iter()
            .map(|(path, size)| serde_json::json!({ "path": path, "gzip": size }))
            .collect::<Vec<_>>(),
    })
}

fn ms(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

/// Milliseconds with one decimal, for JSON.
fn millis(time: Duration) -> f64 {
    (ms(time) * 10.0).round() / 10.0
}

/// A path with `/` on every system.
fn slash(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// Prints the `--format json` result on stdout, on one line.
fn print_json(value: &serde_json::Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{value}");
}
