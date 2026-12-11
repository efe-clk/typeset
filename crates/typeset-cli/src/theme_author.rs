//! `typeset theme new`, `typeset theme check`, `typeset theme info`: for
//! people who write themes.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use typeset_site::config::{CONFIG_FILE, is_name};
use typeset_site::templates::THEMES_DIR;
use typeset_site::{theme_check, theme_info};

use crate::theme_cmd::{failed, say};
use crate::{EXIT_FAILED, report};

#[derive(Debug, clap::Args)]
pub(crate) struct NewArgs {
    /// The theme's name: letters, digits, `-` and `_`. The theme is made in
    /// `themes/<name>/` of the site, or in `<name>/` outside a site.
    name: String,

    /// The folder to make it in. Defaults to the current directory.
    #[arg(long)]
    root: Option<PathBuf>,
}

#[derive(Debug, clap::Args)]
pub(crate) struct CheckArgs {
    /// The theme's folder, or the name of a theme in `themes/`. Defaults to
    /// the current directory.
    theme: Option<PathBuf>,

    /// Never download npm packages or the TypeScript compiler.
    #[arg(long)]
    offline: bool,
}

#[derive(Debug, clap::Args)]
pub(crate) struct InfoArgs {
    /// The name of a theme in `themes/`, or a theme's folder. Defaults to
    /// the current directory.
    theme: Option<PathBuf>,

    /// `md`: a Markdown table. `json`: one object. Both on stdout.
    #[arg(long, value_enum, default_value_t = InfoFormat::Md)]
    format: InfoFormat,

    /// The language of the descriptions in the table. Defaults to the first
    /// language of the theme.
    #[arg(long)]
    lang: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum InfoFormat {
    Md,
    Json,
}

/// The files of a new theme.
const SKELETON: &[(&str, &str)] = &[
    ("theme.toml", include_str!("skeleton/theme/theme.toml")),
    (
        "templates/base.html",
        include_str!("skeleton/theme/base.html"),
    ),
    (
        "templates/page.html",
        include_str!("skeleton/theme/page.html"),
    ),
    (
        "assets/css/main.css",
        include_str!("skeleton/theme/main.css"),
    ),
    ("i18n/en.toml", include_str!("skeleton/theme/en.toml")),
    ("i18n/tr.toml", include_str!("skeleton/theme/tr.toml")),
    ("README.md", include_str!("skeleton/theme/README.md")),
];

pub(crate) fn new(args: &NewArgs) -> ExitCode {
    let root = match crate::root(args.root.as_ref()) {
        Ok(root) => root,
        Err(message) => return report::setup_error(&message),
    };
    let name = &args.name;
    if !is_name(name) {
        return report::setup_error(&format!(
            "`{name}` is not a theme name: use letters, digits, `-` and `_`"
        ));
    }
    let in_site = root.join(CONFIG_FILE).is_file();
    let folder = if in_site {
        Path::new(THEMES_DIR).join(name)
    } else {
        PathBuf::from(name)
    };
    let dir = root.join(&folder);
    if dir.exists() {
        return report::setup_error(&format!(
            "`{}` already exists; nothing was written",
            folder.display()
        ));
    }
    for (path, text) in SKELETON {
        let text = text
            .replace("{name}", name)
            .replace("{typeset}", &typeset_range());
        if let Err(message) = crate::new::write_new(&dir.join(path), &text) {
            return report::setup_error(&message);
        }
    }
    say(&format!(
        "created the theme `{name}` in {}/",
        folder.display()
    ));
    if in_site {
        say(&format!(
            "to use it, write `theme = \"{name}\"` in {CONFIG_FILE}"
        ));
    }
    say(&format!(
        "before publishing it: typeset theme check {}",
        folder.display()
    ));
    ExitCode::SUCCESS
}

/// The typeset versions a new theme says it works with: from this one up to
/// the next major version.
fn typeset_range() -> String {
    let major: u32 = env!("CARGO_PKG_VERSION_MAJOR").parse().unwrap_or_default();
    format!(
        ">={major}.{}, <{}.0",
        env!("CARGO_PKG_VERSION_MINOR"),
        major + 1
    )
}

pub(crate) fn check(args: &CheckArgs) -> ExitCode {
    let found = match theme_check::check(&theme_dir(args.theme.as_ref()), args.offline) {
        Ok(found) => found,
        Err(message) => return failed(&message),
    };
    report::diagnostics(&found.warnings);
    report::diagnostics(&found.errors);
    let sample = if found.pages > 0 {
        format!(
            "; built a sample site with {} pages in {}",
            found.pages,
            found.languages.join(", ")
        )
    } else {
        String::new()
    };
    say(&format!(
        "checked the theme `{}` {}: {} errors, {} warnings{sample}",
        found.name,
        found.version,
        found.errors.len(),
        found.warnings.len()
    ));
    // Like `build --strict`: a theme to publish has no warnings either.
    if found.errors.is_empty() && found.warnings.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(EXIT_FAILED)
    }
}

pub(crate) fn info(args: &InfoArgs) -> ExitCode {
    let theme = match theme_info::load(&theme_dir(args.theme.as_ref())) {
        Ok(theme) => theme,
        Err(message) => return failed(&message),
    };
    let text = match args.format {
        InfoFormat::Json => format!("{}\n", theme_info::json(&theme)),
        InfoFormat::Md => {
            let first = theme
                .manifest
                .as_ref()
                .and_then(|manifest| manifest.languages.first());
            let lang = args.lang.as_ref().or(first);
            theme_info::markdown(&theme, lang.map_or("en", String::as_str))
        }
    };
    let _ = std::io::stdout().lock().write_all(text.as_bytes());
    ExitCode::SUCCESS
}

/// The folder of the theme given as a name in `themes/` or as a folder; the
/// current directory without one.
fn theme_dir(theme: Option<&PathBuf>) -> PathBuf {
    let Some(theme) = theme else {
        return PathBuf::from(".");
    };
    let installed = Path::new(THEMES_DIR).join(theme);
    if installed.is_dir() {
        installed
    } else {
        theme.clone()
    }
}
