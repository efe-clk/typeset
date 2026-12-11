//! `typeset doctor`: checks the site and the machine without compiling pages,
//! and explains what is wrong.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anstyle::{AnsiColor, Style};
use typeset_site::cache::CACHE_DIR;
use typeset_site::output::DEFAULT_OUT_DIR;
use typeset_site::{LoadOptions, Site, SiteOptions};
use typeset_typst::{Environment, EnvironmentOptions};

use crate::{EXIT_FAILED, report};

#[derive(Debug, clap::Args)]
pub(crate) struct DoctorArgs {
    /// The site folder (with `site.toml`). Defaults to the current directory.
    #[arg(long)]
    root: Option<PathBuf>,

    /// Configuration profile: `[env.<name>]` in `site.toml`.
    /// Defaults to `TYPESET_ENV`, then `production`.
    #[arg(long)]
    env: Option<String>,

    /// The output folder, relative to the site folder.
    #[arg(long, default_value = DEFAULT_OUT_DIR)]
    out: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Level {
    Ok,
    Warning,
    Error,
}

/// One line of the report.
struct Finding {
    level: Level,
    topic: &'static str,
    message: String,
}

#[derive(Default)]
struct Report(Vec<Finding>);

impl Report {
    fn add(&mut self, level: Level, topic: &'static str, message: impl Into<String>) {
        self.0.push(Finding {
            level,
            topic,
            message: message.into(),
        });
    }

    fn count(&self, level: Level) -> usize {
        self.0
            .iter()
            .filter(|finding| finding.level == level)
            .count()
    }
}

pub(crate) fn run(args: &DoctorArgs) -> ExitCode {
    let root = match crate::root(args.root.as_ref()) {
        Ok(root) => root,
        Err(message) => return report::setup_error(&message),
    };
    let mut report = Report::default();
    check_site(&mut report, &root, args);
    check_environment(&mut report, &root);
    check_cache(&mut report, &root);

    let mut out = format!(
        "typeset {} (Typst {}) in {}\n\n",
        env!("CARGO_PKG_VERSION"),
        typeset_typst::TYPST_VERSION,
        root.display()
    );
    let width = report.0.iter().map(|f| f.topic.len()).max().unwrap_or(0);
    for finding in &report.0 {
        let (label, style) = match finding.level {
            Level::Ok => ("ok", AnsiColor::Green.on_default()),
            Level::Warning => ("warning", AnsiColor::Yellow.on_default().bold()),
            Level::Error => ("error", AnsiColor::Red.on_default().bold()),
        };
        let bold = Style::new().bold();
        // Continuation lines line up with the message.
        let indent = " ".repeat(width + 13);
        let message = finding.message.replace('\n', &format!("\n{indent}"));
        out += &format!(
            "  {style}{label:<7}{style:#}  {bold}{:<width$}{bold:#}  {message}\n",
            finding.topic
        );
    }
    let (errors, warnings) = (report.count(Level::Error), report.count(Level::Warning));
    out += &if errors + warnings == 0 {
        "\nno problems found; `typeset check` compiles every page\n".to_owned()
    } else {
        format!(
            "\n{}, {}\n",
            plural(errors, "error", "errors"),
            plural(warnings, "warning", "warnings")
        )
    };
    let _ = anstream::stdout().lock().write_all(out.as_bytes());
    if errors > 0 {
        ExitCode::from(EXIT_FAILED)
    } else {
        ExitCode::SUCCESS
    }
}

/// `site.toml`, content, templates and the output folder.
fn check_site(report: &mut Report, root: &Path, args: &DoctorArgs) {
    let options = SiteOptions {
        config: LoadOptions {
            profile: args.env.clone(),
            default_profile: "production".into(),
            vars: std::env::vars().collect(),
            overrides: Vec::new(),
        },
        offline: true,
        ..SiteOptions::default()
    };
    let site = match Site::load(root, &options) {
        Ok(site) => site,
        Err(err) => {
            report.add(Level::Error, "site", err.to_string());
            return;
        }
    };
    let config = &site.config;
    report.add(
        Level::Ok,
        "site",
        format!(
            "\"{}\" at {} (profile `{}`)",
            config.title, config.base_url, config.profile
        ),
    );
    let host = config.base_url.host_str().unwrap_or_default();
    if config.base_url.scheme() == "http" && !["localhost", "127.0.0.1", "[::1]"].contains(&host) {
        report.add(
            Level::Warning,
            "site",
            "`base_url` uses http; browsers warn on sites without https",
        );
    }

    let pages = &site.content.pages;
    let mut languages: Vec<&str> = pages.iter().map(|page| page.lang.as_str()).collect();
    languages.sort_unstable();
    languages.dedup();
    if pages.is_empty() {
        report.add(
            Level::Warning,
            "content",
            "no pages in `content/`; `typeset new page` creates one",
        );
    } else {
        report.add(
            Level::Ok,
            "content",
            format!(
                "{} pages in {} ({}), {} collections",
                pages.len(),
                plural(languages.len(), "language", "languages"),
                languages.join(", "),
                site.content.collections.len()
            ),
        );
    }
    for lang in &config.languages {
        if !languages.contains(&lang.as_str()) && *lang != config.default_lang {
            report.add(
                Level::Warning,
                "content",
                format!("the language `{lang}` is configured, but no page is in it"),
            );
        }
    }
    report.add(Level::Ok, "templates", "all templates compile");

    let lock = typeset_site::lock::check(root);
    for message in lock.errors {
        report.add(Level::Error, "themes", message);
    }
    for message in lock.warnings {
        report.add(Level::Warning, "themes", message);
    }
    if lock.matching > 0 {
        report.add(
            Level::Ok,
            "themes",
            plural(lock.matching, "theme matches", "themes match")
                + &format!(" {}", typeset_site::lock::LOCK_FILE),
        );
    }

    match typeset_site::output::check_out(root, &args.out) {
        Ok(()) => report.add(
            Level::Ok,
            "output",
            format!("the site can be written to `{}`", args.out.display()),
        ),
        Err(message) => report.add(Level::Error, "output", message),
    }
}

/// Fonts and packages.
fn check_environment(report: &mut Report, root: &Path) {
    let options = EnvironmentOptions::new(root);
    let env = match Environment::new(&options) {
        Ok(env) => env,
        Err(err) => {
            report.add(Level::Error, "fonts", err.to_string());
            return;
        }
    };
    let fonts = env.fonts();
    if fonts.site_families.is_empty() {
        let message = if root.join("fonts").is_dir() {
            "`fonts/` has no font files; pages use only the fonts built into typeset"
        } else {
            "no `fonts/` folder; pages use only the fonts built into typeset"
        };
        report.add(Level::Ok, "fonts", message);
    } else {
        report.add(
            Level::Ok,
            "fonts",
            format!("from `fonts/`: {}", fonts.site_families.join(", ")),
        );
    }

    let packages = env.packages();
    let mut found = Vec::new();
    for dir in &packages.dirs {
        let shown = shown_path(root, dir);
        found.push(if dir.is_dir() {
            format!(
                "{shown} ({})",
                plural(count_packages(dir), "package", "packages")
            )
        } else {
            format!("{shown} (missing)")
        });
    }
    report.add(
        Level::Ok,
        "packages",
        format!("looked up in: {}", found.join(", ")),
    );
    match &packages.cache {
        Some(cache) => {
            let shown = shown_path(root, cache);
            match writable(cache) {
                Ok(()) => report.add(
                    Level::Ok,
                    "packages",
                    format!("downloads are kept in {shown}"),
                ),
                Err(err) => report.add(
                    Level::Warning,
                    "packages",
                    format!(
                        "cannot write to the download folder {shown}: {err}\n\
                         `@preview` packages that are not there yet cannot be downloaded"
                    ),
                ),
            }
        }
        None => report.add(
            Level::Warning,
            "packages",
            "there is no download folder; `@preview` packages cannot be downloaded",
        ),
    }
}

/// The page cache.
fn check_cache(report: &mut Report, root: &Path) {
    let dir = root.join(CACHE_DIR);
    let (mut files, mut bytes) = (0, 0);
    for entry in fs::read_dir(dir.join("pages"))
        .into_iter()
        .flatten()
        .flatten()
    {
        if let Ok(meta) = entry.metadata() {
            files += 1;
            bytes += meta.len();
        }
    }
    if files == 0 {
        report.add(Level::Ok, "cache", "empty; the next build fills it");
    } else {
        report.add(
            Level::Ok,
            "cache",
            format!(
                "{} in `{CACHE_DIR}`, {:.1} MB; `typeset clean` removes it",
                plural(files, "page", "pages"),
                bytes as f64 / 1_000_000.0
            ),
        );
    }
}

/// How many packages a folder laid out as `<namespace>/<name>/<version>/`
/// has.
fn count_packages(dir: &Path) -> usize {
    let entries = |dir: &Path| -> Vec<PathBuf> {
        fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect()
    };
    entries(dir)
        .iter()
        .flat_map(|namespace| entries(namespace))
        .map(|name| entries(&name).len())
        .sum()
}

/// Whether files can be created in `dir`. A missing folder is created by
/// the first download, not here.
fn writable(dir: &Path) -> std::io::Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    let probe = dir.join(format!(".typeset-doctor-{}", std::process::id()));
    fs::write(&probe, b"")?;
    fs::remove_file(probe)
}

/// A path relative to the site folder if it is inside, else as it is.
fn shown_path(root: &Path, path: &Path) -> String {
    match path.strip_prefix(root) {
        Ok(inside) => format!("`{}`", typeset_site::site::slash_path(inside)),
        Err(_) => format!("`{}`", path.display()),
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}
