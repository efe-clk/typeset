//! Templates: minijinja, in three layers.
//!
//! A template is looked up in the site's `templates/` folder, then in the
//! theme's (`themes/<theme>/templates/`), then among the templates built into
//! tfw (`base.html`, `page.html`, `collection.html`, `taxonomy.html`,
//! `term.html`, `404.html`, and `tfw/head.html`: the description, canonical
//! URL, Open Graph, Twitter, JSON-LD and feed tags of the `<head>`, for
//! themes with their own `base.html` to include). So a site works without any template, and a site can replace
//! any single template of its theme.
//!
//! Every template is compiled when the site is loaded, so syntax errors show
//! up at once. Undefined values are errors (a typo is never silently empty);
//! use `is defined` or the `default` filter for optional values.

use crate::site::slash_path;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use minijinja::value::Kwargs;
use minijinja::{
    AutoEscape, Environment, Error, ErrorKind, Output, State, UndefinedBehavior, Value,
};
use url::Url;

use crate::config::Config;
use crate::data;

/// The site's templates folder.
pub const TEMPLATES_DIR: &str = "templates";

/// The folder with themes.
pub const THEMES_DIR: &str = "themes";

/// The template of a page whose frontmatter names none.
pub const DEFAULT_TEMPLATE: &str = "page.html";

/// The context variable with the published assets, for `asset()`.
pub(crate) const ASSETS_VAR: &str = "__tfw_assets";

/// Templates built into tfw.
const BUILT_IN: &[(&str, &str)] = &[
    ("base.html", include_str!("templates/base.html")),
    ("page.html", include_str!("templates/page.html")),
    ("collection.html", include_str!("templates/collection.html")),
    ("taxonomy.html", include_str!("templates/taxonomy.html")),
    ("term.html", include_str!("templates/term.html")),
    ("404.html", include_str!("templates/404.html")),
    ("tfw/head.html", include_str!("templates/tfw/head.html")),
];

/// The loaded templates of a site.
pub struct Templates {
    env: Environment<'static>,
    /// Where each template comes from, for messages.
    origins: BTreeMap<String, String>,
}

impl Templates {
    /// Loads and compiles all templates. Reports every broken template.
    pub fn load(root: &Path, config: &Config) -> Result<Self, Vec<String>> {
        let mut sources: BTreeMap<String, (String, String)> = BUILT_IN
            .iter()
            .map(|(name, source)| {
                (
                    (*name).to_owned(),
                    ((*source).to_owned(), "built into tfw".to_owned()),
                )
            })
            .collect();
        let mut errors = Vec::new();

        let mut layers = Vec::new();
        if let Some(theme) = &config.theme {
            let dir = Path::new(THEMES_DIR).join(theme);
            if !root.join(&dir).is_dir() {
                return Err(vec![format!(
                    "the theme `{theme}` does not exist; expected the folder `{}`",
                    slash_path(&dir)
                )]);
            }
            layers.push(dir.join(TEMPLATES_DIR));
        }
        layers.push(PathBuf::from(TEMPLATES_DIR));
        for layer in layers {
            if root.join(&layer).is_dir() {
                read_dir(root, &layer, &layer, &mut sources, &mut errors);
            }
        }

        let mut env = Environment::new();
        env.set_undefined_behavior(UndefinedBehavior::Strict);
        env.set_formatter(format_value);
        let base_path = data::base_path(config).to_owned();
        let base_url = config.base_url.clone();
        env.add_function("url", move |path: &str, kwargs: Kwargs| {
            url(path, &base_path, &base_url, kwargs)
        });
        env.add_function("asset", asset);
        env.add_filter("date", date);

        let mut origins = BTreeMap::new();
        for (name, (source, origin)) in sources {
            if let Err(err) = env.add_template_owned(name.clone(), source) {
                errors.push(format!("{origin}: {}", describe(&err)));
            }
            origins.insert(name, origin);
        }
        if errors.is_empty() {
            Ok(Self { env, origins })
        } else {
            Err(errors)
        }
    }

    /// Renders the template `name` with `context`.
    pub fn render(&self, name: &str, context: &Value) -> Result<String, String> {
        let template = self.env.get_template(name).map_err(|err| {
            if err.kind() == ErrorKind::TemplateNotFound {
                format!(
                    "the template `{name}` does not exist (looked in `{TEMPLATES_DIR}/`, the \
                     theme's `{TEMPLATES_DIR}/` and the built-in templates)"
                )
            } else {
                describe(&err)
            }
        })?;
        template.render(context).map_err(|err| {
            let origin = err
                .name()
                .and_then(|name| self.origins.get(name))
                .map(|origin| format!("{origin}: "))
                .unwrap_or_default();
            format!("{origin}{}", describe(&err))
        })
    }
}

/// `asset("css/style.css")`: the URL of a file in `assets/`, with its
/// content hash in the name.
fn asset(state: &State<'_, '_>, path: &str) -> Result<Value, Error> {
    let url = state
        .lookup(ASSETS_VAR)
        .and_then(|assets| {
            assets
                .get_item(&Value::from(path.trim_start_matches('/')))
                .ok()
        })
        .filter(|url| !url.is_undefined());
    url.ok_or_else(|| {
        Error::new(
            ErrorKind::InvalidOperation,
            format!(
                "asset(\"{path}\"): there is no `assets/{}` (files whose name starts with \
                 `_` are only for importing)",
                path.trim_start_matches('/')
            ),
        )
    })
}

/// Reads the templates under `dir` (relative to `root`) into `sources`,
/// named by their path relative to `layer`.
fn read_dir(
    root: &Path,
    layer: &Path,
    dir: &Path,
    sources: &mut BTreeMap<String, (String, String)>,
    errors: &mut Vec<String>,
) {
    let entries = match fs::read_dir(root.join(dir)) {
        Ok(entries) => entries,
        Err(err) => return errors.push(format!("{}: cannot read: {err}", dir.display())),
    };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = dir.join(entry.file_name());
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        if root.join(&path).is_dir() {
            read_dir(root, layer, &path, sources, errors);
            continue;
        }
        let name: Vec<String> = path
            .strip_prefix(layer)
            .expect("inside the layer")
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect();
        match fs::read_to_string(root.join(&path)) {
            Ok(source) => {
                sources.insert(name.join("/"), (source, slash_path(&path)));
            }
            Err(err) => errors.push(format!("{}: cannot read: {err}", slash_path(&path))),
        }
    }
}

/// An error with its location and the error it was caused by.
fn describe(err: &Error) -> String {
    let mut message = err.to_string();
    let mut source = std::error::Error::source(err);
    while let Some(cause) = source {
        message.push_str(&format!(": {cause}"));
        source = cause.source();
    }
    message
}

/// Writes a value into the output. `none` prints nothing. In HTML, only `&`,
/// `<`, `>`, `"` and `'` are escaped; minijinja's default also escapes `/`,
/// which makes URLs hard to read without making anything safer.
fn format_value(
    out: &mut Output<'_>,
    state: &mut State<'_, '_>,
    value: &Value,
) -> Result<(), Error> {
    // `none` prints nothing, rather than the word "none".
    if value.is_none() {
        return Ok(());
    }
    let escape = matches!(state.auto_escape(), AutoEscape::Html)
        && !value.is_safe()
        && !value.is_undefined();
    if !escape {
        return minijinja::escape_formatter(out, state, value);
    }
    let text = value.to_string();
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            c => escaped.push(c),
        }
    }
    out.write_str(&escaped)
        .map_err(|err| Error::new(ErrorKind::WriteFailure, "cannot write").with_source(err))
}

/// `url(path)`: a site path (`/news/`) as a link target, with the path of
/// `base_url` in front. `url(path, absolute=true)` gives the full URL.
/// Absolute URLs are returned as they are.
fn url(path: &str, base_path: &str, base_url: &Url, kwargs: Kwargs) -> Result<String, Error> {
    let absolute: bool = kwargs.get::<Option<bool>>("absolute")?.unwrap_or(false);
    kwargs.assert_all_used()?;
    if Url::parse(path).is_ok() {
        return Ok(path.to_owned());
    }
    let Some(relative) = path.strip_prefix('/') else {
        return Err(Error::new(
            ErrorKind::InvalidOperation,
            format!("url: `{path}` must start with `/`"),
        ));
    };
    if absolute {
        base_url
            .join(relative)
            .map(String::from)
            .map_err(|err| Error::new(ErrorKind::InvalidOperation, format!("url: {err}")))
    } else {
        Ok(format!("{base_path}{path}"))
    }
}

/// `date` filter: formats an ISO 8601 date (`2026-12-01` or
/// `2026-12-01T09:30:00`) with the same components as Typst's
/// `datetime.display`: `[year]`, `[month]`, `[day]`, `[hour]`, `[minute]`,
/// `[second]`. Without a format: `[year]-[month]-[day]`.
fn date(_: &State<'_, '_>, value: &str, format: Option<&str>) -> Result<String, Error> {
    let invalid = || {
        Error::new(
            ErrorKind::InvalidOperation,
            format!("date: `{value}` is not a date like `2026-12-01`"),
        )
    };
    let (day_part, time_part) = match value.split_once('T') {
        Some((date, time)) => (date, Some(time)),
        None => (value, None),
    };
    let numbers = |text: &str| -> Option<Vec<String>> {
        let parts: Vec<String> = text.split([':', '-']).map(str::to_owned).collect();
        (parts.len() == 3 && parts.iter().all(|p| p.chars().all(|c| c.is_ascii_digit())))
            .then_some(parts)
    };
    let date = numbers(day_part).ok_or_else(invalid)?;
    let time = match time_part {
        Some(time) => Some(numbers(time).ok_or_else(invalid)?),
        None => None,
    };

    let mut out = String::new();
    let mut rest = format.unwrap_or("[year]-[month]-[day]");
    while let Some(start) = rest.find('[') {
        out.push_str(&rest[..start]);
        let Some(end) = rest[start..].find(']') else {
            return Err(Error::new(
                ErrorKind::InvalidOperation,
                "date: unclosed `[` in the format",
            ));
        };
        let component = &rest[start + 1..start + end];
        let value = match (component, &time) {
            ("year", _) => &date[0],
            ("month", _) => &date[1],
            ("day", _) => &date[2],
            ("hour", Some(time)) => &time[0],
            ("minute", Some(time)) => &time[1],
            ("second", Some(time)) => &time[2],
            ("hour" | "minute" | "second", None) => {
                return Err(Error::new(
                    ErrorKind::InvalidOperation,
                    format!("date: `{value}` has no time for `[{component}]`"),
                ));
            }
            _ => {
                return Err(Error::new(
                    ErrorKind::InvalidOperation,
                    format!(
                        "date: unknown component `[{component}]`; use [year], [month], [day], \
                         [hour], [minute] or [second]"
                    ),
                ));
            }
        };
        out.push_str(value);
        rest = &rest[start + end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render_date(value: &str, format: Option<&str>) -> Result<String, Error> {
        let env = Environment::new();
        let state = env.empty_state();
        date(&state, value, format)
    }

    #[test]
    fn formats_dates() {
        assert_eq!(render_date("2026-12-01", None).unwrap(), "2026-12-01");
        assert_eq!(
            render_date(
                "2026-12-01T09:05:00",
                Some("[day].[month].[year] [hour]:[minute]")
            )
            .unwrap(),
            "01.12.2026 09:05"
        );
        assert!(render_date("2026-12-01", Some("[hour]")).is_err());
        assert!(render_date("2026-12-01", Some("[weekday]")).is_err());
        assert!(render_date("yesterday", None).is_err());
    }

    #[test]
    fn urls() {
        let base = Url::parse("https://example.com/blog/").unwrap();
        let call = |path: &str, absolute: bool| {
            let kwargs = Kwargs::from_iter([("absolute", Value::from(absolute))]);
            url(path, "/blog", &base, kwargs)
        };
        assert_eq!(call("/news/", false).unwrap(), "/blog/news/");
        assert_eq!(
            call("/news/", true).unwrap(),
            "https://example.com/blog/news/"
        );
        assert_eq!(call("https://x.org/", false).unwrap(), "https://x.org/");
        assert!(call("news/", false).is_err());
    }
}
