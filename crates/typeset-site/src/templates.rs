//! Templates: minijinja, in three layers.
//!
//! A template is looked up in the site's `templates/` folder, then in the
//! theme's (`themes/<theme>/templates/`), then among the templates built into
//! typeset (`base.html`, `page.html`, `collection.html`, `taxonomy.html`,
//! `term.html`, `404.html`, and `typeset/head.html`: the description, canonical
//! URL, Open Graph, Twitter, JSON-LD and feed tags of the `<head>`, for
//! themes with their own `base.html` to include). So a site works without any template, and a site can replace
//! any single template of its theme.
//!
//! Every template is also reachable by a name that skips the layers above
//! it: `@theme/page.html` is the theme's, `@typeset/page.html` the built-in
//! one. So a site can extend a template of its theme instead of copying it
//! (`{% extends "@theme/page.html" %}`), and keep a built-in part while
//! replacing it (`{% include "@typeset/typeset/head.html" %}`). Names
//! starting with `@` are typeset's: a template folder cannot use them.
//!
//! Values whose names start with `__` are typeset's own, for its built-in
//! parts; a site's or theme's template that uses one gets a warning.
//!
//! `t("key")` gives a word of the interface in the page's language
//! ([`crate::i18n`]).
//!
//! Every template is compiled when the site is loaded, so syntax errors show
//! up at once. Undefined values are errors (a typo is never silently empty);
//! use `is defined` or the `default` filter for optional values.

use crate::site::slash_path;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use minijinja::value::Kwargs;
use minijinja::{
    AutoEscape, Environment, Error, ErrorKind, Output, State, UndefinedBehavior, Value,
};
use url::Url;

use crate::config::Config;
use crate::data;
use crate::i18n::I18n;
use crate::islands::{self, Loaded, Loading};
use crate::theme::Theme;

/// The site's templates folder.
pub const TEMPLATES_DIR: &str = "templates";

/// The folder with themes.
pub const THEMES_DIR: &str = "themes";

/// The template of a page whose frontmatter names none.
pub const DEFAULT_TEMPLATE: &str = "page.html";

/// The context variable with the published assets, for `asset()`.
pub(crate) const ASSETS_VAR: &str = "__typeset_assets";

/// The context variable with the parts each script imports, for `script()`.
pub(crate) const PRELOAD_VAR: &str = "__typeset_preload";
/// The hidden variable `script()` finds `integrity` values in: URL →
/// `sha384-…` (`[scripts] integrity`).
pub(crate) const INTEGRITY_VAR: &str = "__typeset_integrity";

/// The name prefix of the theme's templates.
pub const THEME_PREFIX: &str = "@theme/";
/// The name prefix of one theme's own templates: `@theme:default/page.html`.
pub const THEME_NAMED_PREFIX: &str = "@theme:";
/// The name prefix of the built-in templates.
pub const BUILT_IN_PREFIX: &str = "@typeset/";

/// Templates built into typeset.
const BUILT_IN: &[(&str, &str)] = &[
    ("base.html", include_str!("templates/base.html")),
    ("page.html", include_str!("templates/page.html")),
    ("collection.html", include_str!("templates/collection.html")),
    ("taxonomy.html", include_str!("templates/taxonomy.html")),
    ("term.html", include_str!("templates/term.html")),
    ("404.html", include_str!("templates/404.html")),
    (
        "typeset/head.html",
        include_str!("templates/typeset/head.html"),
    ),
    (
        "typeset/search.html",
        include_str!("templates/typeset/search.html"),
    ),
];

/// The loaded templates of a site.
pub struct Templates {
    env: Environment<'static>,
    i18n: Arc<I18n>,
    /// Where each template comes from, for messages.
    origins: BTreeMap<String, String>,
    /// A hash of every template's source and every word: the same for the
    /// same templates.
    fingerprint: blake3::Hash,
    /// Problems that do not stop the build: internal values used.
    warnings: Vec<String>,
}

impl Templates {
    /// Loads and compiles all templates. Reports every broken template.
    pub fn load(root: &Path, config: &Config, theme: Option<&Theme>) -> Result<Self, Vec<String>> {
        let mut sources: BTreeMap<String, (String, String)> = BUILT_IN
            .iter()
            .map(|(name, source)| {
                (
                    (*name).to_owned(),
                    ((*source).to_owned(), "built into typeset".to_owned()),
                )
            })
            .collect();
        // The built-in templates under their own names too.
        for (name, source) in BUILT_IN {
            sources.insert(
                format!("{BUILT_IN_PREFIX}{name}"),
                ((*source).to_owned(), "built into typeset".to_owned()),
            );
        }
        let mut errors = Vec::new();
        let theme_dirs = theme.map(Theme::dirs).unwrap_or_default();
        let i18n = Arc::new(I18n::load(root, &theme_dirs).unwrap_or_else(|i18n_errors| {
            errors.extend(i18n_errors);
            I18n::default()
        }));

        // Lowest first: the farthest theme a theme extends, …, the site's
        // theme, the site. With each theme layer, the name of its theme.
        let mut layers: Vec<(PathBuf, Option<&str>)> = theme
            .map(|theme| {
                theme
                    .chain()
                    .map(|t| (t.dir.join(TEMPLATES_DIR), Some(t.name.as_str())))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        layers.reverse();
        layers.push((PathBuf::from(TEMPLATES_DIR), None));
        let mut warnings = Vec::new();
        for (layer, theme_name) in layers {
            if !root.join(&layer).is_dir() {
                continue;
            }
            let mut own = BTreeMap::new();
            read_dir(root, &layer, &layer, &mut own, &mut errors);
            for (name, (source, origin)) in own {
                if name.starts_with('@') {
                    errors.push(format!(
                        "{origin}: names starting with `@` are typeset's (`{THEME_PREFIX}…`, \
                         `{BUILT_IN_PREFIX}…`); rename the file or folder"
                    ));
                    continue;
                }
                for internal in internal_names(&source) {
                    warnings.push(format!(
                        "{origin}: `{internal}` is internal to typeset and may change in any \
                         release; use the documented values and functions (docs/reference/surface.md)"
                    ));
                }
                if let Some(theme_name) = theme_name {
                    sources.insert(
                        format!("{THEME_PREFIX}{name}"),
                        (source.clone(), origin.clone()),
                    );
                    sources.insert(
                        format!("{THEME_NAMED_PREFIX}{theme_name}/{name}"),
                        (source.clone(), origin.clone()),
                    );
                }
                sources.insert(name, (source, origin));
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
        env.add_function("script", script);
        let runtime = format!("{}/{}", data::base_path(config), islands::RUNTIME.0);
        env.add_function(
            "island",
            move |state: &State<'_, '_>, path: &str, kwargs: Kwargs| {
                island(state, path, &runtime, kwargs)
            },
        );
        let words = i18n.clone();
        env.add_function(
            "t",
            move |state: &State<'_, '_>, key: &str, kwargs: Kwargs| {
                translate(&words, state, key, &kwargs)
            },
        );
        env.add_filter("group_by", crate::queries::group_by);
        let words = i18n.clone();
        env.add_filter(
            "date",
            move |state: &State<'_, '_>, value: &str, format: Option<&str>| {
                date(&words, state, value, format)
            },
        );

        let mut hasher = blake3::Hasher::new();
        for (name, (source, _)) in &sources {
            for part in [name, source] {
                hasher.update(&(part.len() as u64).to_le_bytes());
                hasher.update(part.as_bytes());
            }
        }
        i18n.hash_into(&mut hasher);
        let fingerprint = hasher.finalize();
        let mut origins = BTreeMap::new();
        for (name, (source, origin)) in sources {
            if let Err(err) = env.add_template_owned(name.clone(), source) {
                errors.push(format!("{origin}: {}", describe(&err)));
            }
            origins.insert(name, origin);
        }
        if errors.is_empty() {
            Ok(Self {
                env,
                i18n,
                origins,
                fingerprint,
                warnings,
            })
        } else {
            Err(errors)
        }
    }

    /// Problems that do not stop the build, one message each.
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// A hash of the templates and the words, for [`crate::reuse`].
    pub fn fingerprint(&self) -> blake3::Hash {
        self.fingerprint
    }

    /// The words of the interface.
    pub fn i18n(&self) -> &I18n {
        &self.i18n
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

/// `script("js/main.ts")`: the `<script type="module">` of a compiled
/// TypeScript file, after a `<link rel="modulepreload">` for each part it
/// imports, so the browser fetches them all at once.
fn script(state: &State<'_, '_>, path: &str) -> Result<Value, Error> {
    let logical = path.trim_start_matches('/');
    if !is_typescript(logical) {
        return Err(Error::new(
            ErrorKind::InvalidOperation,
            format!(
                "script(\"{path}\"): only TypeScript files (`.ts`, `.tsx`) are compiled; \
                 use asset() for other files"
            ),
        ));
    }
    let url = asset(state, path)?;
    let integrity = |url: &str| {
        integrity(state, url).map_or_else(String::new, |value| {
            format!(" integrity=\"{}\"", escape_attribute(&value))
        })
    };
    let mut html = String::new();
    for part in parts(state, logical)? {
        html += &format!(
            "<link rel=\"modulepreload\" href=\"{}\"{}>\n",
            escape_attribute(&part),
            integrity(&part)
        );
    }
    let url = url.to_string();
    html += &format!(
        "<script type=\"module\" src=\"{}\"{}></script>",
        escape_attribute(&url),
        integrity(&url)
    );
    Ok(Value::from_safe_string(html))
}

/// The `integrity` of a script's URL, with `[scripts] integrity`.
fn integrity(state: &State<'_, '_>, url: &str) -> Option<String> {
    state
        .lookup(INTEGRITY_VAR)
        .and_then(|map| map.get_item(&Value::from(url)).ok())
        .filter(|value| !value.is_undefined())
        .map(|value| value.to_string())
}

/// The URLs of the parts a script imports before it runs.
fn parts(state: &State<'_, '_>, logical: &str) -> Result<Vec<String>, Error> {
    state
        .lookup(PRELOAD_VAR)
        .and_then(|preload| preload.get_item(&Value::from(logical)).ok())
        .filter(|parts| !parts.is_undefined())
        .map_or_else(
            || Ok(Vec::new()),
            |parts| Ok(parts.try_iter()?.map(|part| part.to_string()).collect()),
        )
}

/// `island("islands/search.tsx", props={…}, load="idle", body=…)`: the same
/// as `island()` of `@typeset/web`. `body` is text, or HTML if it is safe
/// (`{% set body %}…{% endset %}`).
fn island(
    state: &State<'_, '_>,
    path: &str,
    runtime: &str,
    kwargs: Kwargs,
) -> Result<Value, Error> {
    let invalid = |message: String| {
        Error::new(
            ErrorKind::InvalidOperation,
            format!("island(\"{path}\"): {message}"),
        )
    };
    let logical = path.trim_start_matches('/');
    typeset_typst::check_script(logical).map_err(invalid)?;
    let load: Option<&str> = kwargs.get("load")?;
    let load = load.unwrap_or("load");
    typeset_typst::check_load(load).map_err(invalid)?;
    let margin: Option<&str> = kwargs.get("margin")?;
    if let Some(margin) = margin {
        typeset_typst::check_margin(margin).map_err(invalid)?;
    }
    let timeout: Option<u32> = kwargs.get("timeout")?;
    let props: Option<Value> = kwargs.get("props")?;
    let props = match props {
        None => "{}".to_owned(),
        Some(props) => match serde_json::to_value(&props) {
            Ok(props @ serde_json::Value::Object(_)) => props.to_string(),
            Ok(_) => return Err(invalid("`props` must be a map, like {\"start\": 3}".into())),
            Err(err) => return Err(invalid(format!("`props` has no JSON form: {err}"))),
        },
    };
    let tag: Option<&str> = kwargs.get("tag")?;
    let mut element = typeset_html::Element::try_new(tag.unwrap_or("div"))
        .map_err(|err| invalid(format!("`tag`: {err}")))?;
    let id: Option<&str> = kwargs.get("id")?;
    let class: Option<&str> = kwargs.get("class")?;
    for (name, value) in [("id", id), ("class", class)] {
        if let Some(value) = value {
            element = element.attr(name, value);
        }
    }
    let body: Option<Value> = kwargs.get("body")?;
    if let Some(body) = body {
        element = element.child(if body.is_safe() {
            typeset_html::Node::Raw(body.to_string())
        } else {
            typeset_html::Node::Text(body.to_string())
        });
    }
    kwargs.assert_all_used()?;

    let loaded = |url: String| Loaded {
        integrity: integrity(state, &url),
        url,
    };
    let script = asset(state, path).map_err(|_| {
        invalid(format!(
            "there is no `assets/{logical}`, or it could not be compiled"
        ))
    })?;
    let scripts = islands::Scripts {
        script: loaded(script.to_string()),
        parts: parts(state, logical)?.into_iter().map(loaded).collect(),
        runtime: loaded(runtime.to_owned()),
    };
    let loading = Loading {
        load,
        margin,
        timeout,
    };
    Ok(Value::from_safe_string(typeset_html::serialize(
        &islands::nodes(element, &props, &loading, &scripts),
    )))
}

/// Whether a path names a TypeScript file (`.ts`, `.tsx`).
pub(crate) fn is_typescript(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".ts") || lower.ends_with(".tsx")
}

fn escape_attribute(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The contents of the `{{ … }}` and `{% … %}` tags of a template, each with
/// its byte offset. Comments are left out.
pub(crate) fn tags(source: &str) -> Vec<(usize, &str)> {
    let mut tags = Vec::new();
    let mut at = 0;
    while let Some(found) = source[at..].find('{') {
        let start = at + found + 1;
        let close = match source[start..].chars().next() {
            Some('{') => "}}",
            Some('%') => "%}",
            Some('#') => "#}",
            _ => {
                at = start;
                continue;
            }
        };
        let content = start + 1;
        let end = source[content..]
            .find(close)
            .map_or(source.len(), |found| content + found);
        if close != "#}" {
            tags.push((content, &source[content..end]));
        }
        at = end;
    }
    tags
}

/// The internal names (`__…`) used in the tags of a template.
fn internal_names(source: &str) -> std::collections::BTreeSet<String> {
    let mut names = std::collections::BTreeSet::new();
    for (_, tag) in tags(source) {
        let bytes = tag.as_bytes();
        let mut i = 0;
        while let Some(found) = tag[i..].find("__") {
            let at = i + found;
            let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
            let len = tag[at..].bytes().take_while(|&b| word(b)).count();
            if (at == 0 || !word(bytes[at - 1])) && len > 2 {
                names.insert(tag[at..at + len].to_owned());
            }
            i = at + len.max(2);
        }
    }
    names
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
        // The Open Graph template is Typst, not a page template.
        if path.extension().is_some_and(|ext| ext == "typ") {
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

/// The page's language, from the context.
fn page_lang(state: &State<'_, '_>) -> Option<String> {
    state
        .lookup("lang")
        .and_then(|lang| lang.as_str().map(str::to_owned))
}

/// `t("key", name=value, ...)`: the word `key` in the page's language, with
/// `{name}` replaced by each value.
fn translate(
    i18n: &I18n,
    state: &State<'_, '_>,
    key: &str,
    kwargs: &Kwargs,
) -> Result<String, Error> {
    let fail = |message: String| {
        Error::new(
            ErrorKind::InvalidOperation,
            format!("t(\"{key}\"): {message}"),
        )
    };
    let lang = page_lang(state).ok_or_else(|| fail("the page has no `lang`".into()))?;
    let mut text = i18n.text(&lang, key).map_err(fail)?.to_owned();
    for name in kwargs.args() {
        let value: Value = kwargs.get(name)?;
        text = text.replace(&format!("{{{name}}}"), &value.to_string());
    }
    Ok(text)
}

/// `date` filter: formats an ISO 8601 date (`2026-12-01` or
/// `2026-12-01T09:30:00`) with the components of Typst's
/// `datetime.display`: `[year]`, `[month]`, `[day]`, `[hour]`, `[minute]`,
/// `[second]`. Without a format: `[year]-[month]-[day]`.
///
/// Modifiers: `padding:none` drops the leading zero (`[day padding:none]`:
/// `3`); `[month repr:long]` and `[month repr:short]` give the month's name
/// in the page's language (`months.long`, `months.short`).
fn date(
    i18n: &I18n,
    state: &State<'_, '_>,
    value: &str,
    format: Option<&str>,
) -> Result<String, Error> {
    let fail =
        |message: String| Error::new(ErrorKind::InvalidOperation, format!("date: {message}"));
    let invalid = || fail(format!("`{value}` is not a date like `2026-12-01`"));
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
            return Err(fail("unclosed `[` in the format".into()));
        };
        let spec = &rest[start + 1..start + end];
        let mut words = spec.split_whitespace();
        let component = words.next().unwrap_or_default();
        let mut padding = true;
        let mut repr = "numerical";
        for modifier in words {
            match (component, modifier.split_once(':')) {
                (_, Some(("padding", "zero"))) => padding = true,
                (_, Some(("padding", "none"))) => padding = false,
                ("month", Some(("repr", r @ ("numerical" | "long" | "short")))) => repr = r,
                _ => {
                    return Err(fail(format!(
                        "unknown modifier `{modifier}` in `[{spec}]`; use `padding:none`, \
                         or `repr:long` / `repr:short` for the month"
                    )));
                }
            }
        }
        let number = match (component, &time) {
            ("year", _) => &date[0],
            ("month", _) => &date[1],
            ("day", _) => &date[2],
            ("hour", Some(time)) => &time[0],
            ("minute", Some(time)) => &time[1],
            ("second", Some(time)) => &time[2],
            ("hour" | "minute" | "second", None) => {
                return Err(fail(format!("`{value}` has no time for `[{component}]`")));
            }
            _ => {
                return Err(fail(format!(
                    "unknown component `[{component}]`; use [year], [month], [day], \
                     [hour], [minute] or [second]"
                )));
            }
        };
        if repr != "numerical" {
            let lang = page_lang(state).ok_or_else(|| fail("the page has no `lang`".into()))?;
            let names = i18n.list(&lang, &format!("months.{repr}")).map_err(fail)?;
            let month: usize = number.parse().map_err(|_| invalid())?;
            out.push_str(names.get(month.wrapping_sub(1)).ok_or_else(invalid)?);
        } else if padding || component == "year" {
            out.push_str(number);
        } else {
            out.push_str(number.trim_start_matches('0'));
            if number.chars().all(|c| c == '0') {
                out.push('0');
            }
        }
        rest = &rest[start + end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render_date_in(lang: &str, value: &str, format: Option<&str>) -> Result<String, Error> {
        let mut env = Environment::new();
        let i18n = I18n::built_in();
        env.add_filter(
            "date",
            move |state: &State<'_, '_>, value: &str, format: Option<&str>| {
                date(&i18n, state, value, format)
            },
        );
        let template = match format {
            Some(format) => format!("{{{{ value | date({format:?}) }}}}"),
            None => "{{ value | date }}".to_owned(),
        };
        env.render_str(&template, minijinja::context! { value, lang })
    }

    fn render_date(value: &str, format: Option<&str>) -> Result<String, Error> {
        render_date_in("tr", value, format)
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
    fn dates_with_month_names_and_without_padding() {
        let long = Some("[day padding:none] [month repr:long] [year]");
        assert_eq!(render_date("2026-03-01", long).unwrap(), "1 Mart 2026");
        assert_eq!(
            render_date_in(
                "en",
                "2026-12-03",
                Some("[month repr:short] [day padding:none]")
            )
            .unwrap(),
            "Dec 3"
        );
        // English month names for a language typeset has none for are an error:
        // the site must give them.
        let message = render_date_in("de", "2026-12-03", long)
            .unwrap_err()
            .to_string();
        assert!(
            message.contains("there is no `months.long` in `de`"),
            "{message}"
        );
        assert_eq!(
            render_date("2026-12-03T09:05:00", Some("[hour padding:none].[minute]")).unwrap(),
            "9.05"
        );
        assert!(render_date("2026-12-03", Some("[year repr:long]")).is_err());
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
