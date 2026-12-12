//! `typeset theme check`: what is wrong with a theme, before it is
//! published. Its templates and words are read, then a small sample site
//! with every kind of page and element (`theme_sample/`) is built with it.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use html5ever::ParseOpts;
use html5ever::tendril::TendrilSink;
use html5ever::tree_builder::TreeBuilderOpts;
use regex::Regex;
use scraper::{Html, HtmlTreeSink, Selector};
use serde_json::{Map, Value};
use typeset_typst::Diagnostic;

use crate::config::{CONFIG_FILE, LoadOptions};
use crate::i18n::{I18N_DIR, I18n};
use crate::install::{self, Limits};
use crate::lock;
use crate::output::OutputFile;
use crate::schema::{Context, Field, Kind, Schema, suggestion};
use crate::site::{Site, SiteOptions};
use crate::templates::{TEMPLATES_DIR, THEMES_DIR, tags};
use crate::theme::{MAX_DEPTH, THEME_FILE, Theme};

/// What [`check`] found. A theme without problems has no errors and no
/// warnings.
#[derive(Debug, Default)]
pub struct Report {
    pub name: String,
    pub version: String,
    /// The languages the sample site was built in.
    pub languages: Vec<String>,
    /// How many HTML pages the sample site had; 0 if it was not built.
    pub pages: usize,
    pub errors: Vec<Diagnostic>,
    pub warnings: Vec<Diagnostic>,
}

/// A theme copied into a temporary site, with the themes it extends.
pub(crate) struct Staged {
    /// The site's root; removed when dropped.
    pub root: tempfile::TempDir,
    pub theme: Theme,
}

/// Copies the theme in `dir`, and the themes it extends (the folders
/// beside it), into a temporary site and loads it.
pub(crate) fn stage(dir: &Path) -> Result<Staged, String> {
    let root =
        tempfile::tempdir().map_err(|err| format!("cannot make a temporary folder: {err}"))?;
    let dir = fs::canonicalize(dir)
        .map_err(|err| format!("cannot read the folder `{}`: {err}", dir.display()))?;
    if !dir.join(THEME_FILE).is_file() {
        return Err(format!(
            "`{}` is not a theme: it has no `{THEME_FILE}`",
            dir.display()
        ));
    }
    let mut name = None;
    let mut next = dir.clone();
    // One more than allowed, so that `Theme::load` says what is wrong.
    for _ in 0..=MAX_DEPTH {
        let (manifest, _) = install::read_manifest(&next)?;
        let target = root.path().join(THEMES_DIR).join(&manifest.name);
        if target.exists() {
            break;
        }
        install::copy_dir(&next, &target, &mut Limits::default())?;
        name.get_or_insert(manifest.name.clone());
        let Some(parent) = manifest.extends else {
            break;
        };
        next = dir.with_file_name(&parent);
        if !next.join(THEME_FILE).is_file() {
            return Err(format!(
                "{THEME_FILE}: `extends`: the theme `{parent}` is not beside this one; expected \
                 the folder `{}`",
                next.display()
            ));
        }
    }
    let name = name.expect("the first theme is always copied");
    let theme = Theme::load(root.path(), &name)
        .map_err(|err| relative_to_theme(&err.to_string(), &name))?;
    Ok(Staged { root, theme })
}

/// Paths in messages as the theme's author knows them: without the folder
/// of the temporary site.
fn relative_to_theme(message: &str, name: &str) -> String {
    message.replace(&format!("{THEMES_DIR}/{name}/"), "")
}

/// Checks the theme in `dir`. Fails if its `theme.toml` cannot be used.
/// `offline`: never download npm packages or the TypeScript compiler.
pub fn check(dir: &Path, offline: bool) -> Result<Report, String> {
    let Staged { root, theme } = stage(dir)?;
    let root = root.path();
    let manifest = theme.manifest.as_ref().expect("`stage` needs a theme.toml");
    let mut report = Report {
        name: theme.name.clone(),
        version: manifest.version.to_string(),
        languages: languages(root, &theme),
        ..Report::default()
    };
    report.warnings.extend(
        theme
            .compatibility_warnings()
            .into_iter()
            .map(Diagnostic::warning),
    );

    let words = check_templates(root, &theme, &mut report);
    check_words(root, &theme, &words, &mut report);
    match sample_options(&theme.schema) {
        Ok(options) => build_sample(root, &theme, options, offline, &mut report)?,
        Err(setting) => report.warnings.push(Diagnostic::warning(format!(
            "the sample site was not built: the setting `{setting}` is required and no value \
             could be made up for it; give it a `default`"
        ))),
    }

    let prefix = format!("{THEMES_DIR}/{}/", theme.name);
    for diagnostic in report.errors.iter_mut().chain(&mut report.warnings) {
        diagnostic.message = relative_to_theme(&diagnostic.message, &theme.name);
        if let Some(location) = &mut diagnostic.location
            && let Some(file) = location.file.strip_prefix(&prefix)
        {
            location.file = file.to_owned();
        }
    }
    Ok(report)
}

/// The languages the theme says it has words for, else those it has files
/// for, else English.
fn languages(root: &Path, theme: &Theme) -> Vec<String> {
    let declared = theme
        .chain()
        .filter_map(|theme| theme.manifest.as_ref())
        .map(|manifest| &manifest.languages)
        .find(|languages| !languages.is_empty());
    if let Some(languages) = declared {
        return languages.clone();
    }
    let files: BTreeSet<String> = theme
        .dirs()
        .iter()
        .filter_map(|dir| fs::read_dir(root.join(dir).join(I18N_DIR)).ok())
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|file| {
            let name = file.file_name().to_string_lossy().into_owned();
            name.strip_suffix(".toml").map(str::to_owned)
        })
        .collect();
    if files.is_empty() || files.contains("en") {
        // English first: the sample site's texts are English.
        let mut languages = vec!["en".to_owned()];
        languages.extend(files.into_iter().filter(|lang| lang != "en"));
        languages
    } else {
        files.into_iter().collect()
    }
}

/// Reports settings the theme's templates use that its schema does not
/// have. Returns the words they use: `t("…")`.
fn check_templates(root: &Path, theme: &Theme, report: &mut Report) -> BTreeSet<String> {
    static SETTING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"\btheme\.options((?:\.[A-Za-z_][A-Za-z0-9_]*|\[\s*(?:"[^"]*"|'[^']*')\s*\])+)"#,
        )
        .expect("valid")
    });
    static PART: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"\.([A-Za-z_][A-Za-z0-9_]*)|"([^"]*)"|'([^']*)'"#).expect("valid")
    });
    static WORD: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"\bt\(\s*(?:"([^"]+)"|'([^']+)')"#).expect("valid"));

    let mut words = BTreeSet::new();
    let dir = root.join(&theme.dir).join(TEMPLATES_DIR);
    for file in lock::files(&dir).unwrap_or_default() {
        // `og.typ` and `pdf.typ` are Typst.
        if Path::new(&file).extension().is_some_and(|ext| ext == "typ") {
            continue;
        }
        // Unreadable files are reported when the sample site loads.
        let Ok(source) = fs::read_to_string(dir.join(&file)) else {
            continue;
        };
        for (start, tag) in tags(&source) {
            for found in WORD.captures_iter(tag) {
                let word = found.get(1).or(found.get(2)).expect("one is matched");
                words.insert(word.as_str().to_owned());
            }
            for found in SETTING.captures_iter(tag) {
                let whole = found.get(0).expect("the match");
                let mut path: Vec<String> = PART
                    .captures_iter(&found[1])
                    .filter_map(|part| part.iter().skip(1).flatten().next())
                    .map(|part| part.as_str().to_owned())
                    .collect();
                // A method, like `theme.options.items()`.
                if tag[whole.end()..].starts_with('(') {
                    path.pop();
                }
                if let Some(problem) = unknown_setting(&theme.schema, &path) {
                    let line = source[..start + whole.start()].matches('\n').count() + 1;
                    report.errors.push(Diagnostic::error(format!(
                        "{TEMPLATES_DIR}/{file}:{line}: {problem}"
                    )));
                }
            }
        }
    }
    words
}

/// What is wrong with the setting `path`, if the schema does not have it.
fn unknown_setting(schema: &Schema, path: &[String]) -> Option<String> {
    let mut schema = schema;
    for (depth, name) in path.iter().enumerate() {
        let Some(field) = schema.field(name) else {
            let known: Vec<&str> = schema
                .fields
                .iter()
                .map(|(name, _)| name.as_str())
                .collect();
            return Some(format!(
                "`theme.options.{}` is not a setting in {THEME_FILE}{}",
                path[..=depth].join("."),
                suggestion(name, &known)
            ));
        };
        match &field.kind {
            Kind::Object(inner) => schema = inner,
            // What a text or a list offers is not the schema's business.
            _ => return None,
        }
    }
    None
}

/// Reports, for every language of the theme, the words it lacks.
fn check_words(root: &Path, theme: &Theme, used: &BTreeSet<String>, report: &mut Report) {
    // Broken files are reported when the sample site loads.
    let Ok(i18n) = I18n::load(root, &theme.dirs()) else {
        return;
    };
    for lang in &report.languages {
        let missing = i18n.missing(lang, used);
        if !missing.is_empty() {
            report.errors.push(Diagnostic::error(format!(
                "{I18N_DIR}/{lang}.toml: the language `{lang}` lacks these words: {}",
                missing.join(", ")
            )));
        }
    }
}

/// Values for the settings a site must give. Fails with the name of one no
/// value could be made up for.
fn sample_options(schema: &Schema) -> Result<Map<String, Value>, String> {
    let mut values = Map::new();
    for (name, field) in &schema.fields {
        if field.required {
            values.insert(name.clone(), sample_value(&field.kind).ok_or(name)?);
        }
    }
    let checked = schema.check(&values, &Context::default());
    match checked.errors.first() {
        Some(issue) => Err(issue.path.join(".")),
        None => Ok(values),
    }
}

fn sample_value(kind: &Kind) -> Option<Value> {
    Some(match kind {
        // Whether it fits a pattern is checked by the caller.
        Kind::String { min, max, .. } => {
            let length = 6.max(min.unwrap_or(0)).min(max.unwrap_or(usize::MAX));
            "Sample "
                .chars()
                .cycle()
                .take(length)
                .collect::<String>()
                .into()
        }
        Kind::Int { min, max } => 1
            .max(min.unwrap_or(i64::MIN))
            .min(max.unwrap_or(i64::MAX))
            .into(),
        Kind::Float { min, max } => 1f64
            .max(min.unwrap_or(f64::MIN))
            .min(max.unwrap_or(f64::MAX))
            .into(),
        Kind::Bool => true.into(),
        Kind::Color => "#336699".into(),
        Kind::Url => "https://example.com/".into(),
        Kind::Date => "2026-01-15".into(),
        Kind::Datetime => "2026-01-15T09:30:00".into(),
        Kind::Enum(values) => values.first()?.clone().into(),
        Kind::Image => "/sample.svg".into(),
        Kind::Markup => "*Sample* text".into(),
        // Not in themes.
        Kind::Ref(_) => return None,
        Kind::List { items, min, .. } => {
            let item = sample_value(items)?;
            vec![item; min.unwrap_or(0).max(1)].into()
        }
        Kind::Object(schema) => Value::Object(
            schema
                .fields
                .iter()
                .filter(|(_, field): &&(String, Field)| field.required)
                .map(|(name, field)| Some((name.clone(), sample_value(&field.kind)?)))
                .collect::<Option<_>>()?,
        ),
    })
}

/// Writes the sample site around the theme.
fn write_sample(
    root: &Path,
    theme: &Theme,
    options: Map<String, Value>,
    languages: &[String],
) -> Result<(), String> {
    let mut files: BTreeMap<String, String> = BTreeMap::new();
    let mut config: toml::Table =
        toml::from_str(include_str!("theme_sample/site.toml")).expect("the sample is valid");
    config.insert("default_lang".into(), languages[0].clone().into());
    config.insert("languages".into(), languages.to_vec().into());
    let mut setting = toml::Table::new();
    setting.insert("name".into(), theme.name.clone().into());
    let options = toml::Value::try_from(options).map_err(|err| err.to_string())?;
    setting.insert("options".into(), options);
    config.insert("theme".into(), setting.into());
    files.insert(CONFIG_FILE.into(), config.to_string());

    let npm: Map<String, Value> = theme
        .chain()
        .filter_map(|theme| theme.manifest.as_ref())
        .flat_map(|manifest| &manifest.npm)
        .map(|(name, range)| (name.clone(), range.to_string().into()))
        .collect();
    if !npm.is_empty() {
        let package = serde_json::json!({ "private": true, "dependencies": npm });
        files.insert(crate::npm::MANIFEST.into(), package.to_string());
    }

    let picture = include_str!("theme_sample/picture.svg");
    files.insert("static/sample.svg".into(), picture.into());
    for (i, lang) in languages.iter().enumerate() {
        let dir = if i == 0 {
            "content".to_owned()
        } else {
            format!("content/{lang}")
        };
        for (path, text) in [
            ("index.typ", include_str!("theme_sample/index.typ")),
            ("elements.typ", include_str!("theme_sample/elements.typ")),
            ("picture.svg", picture),
            (
                "posts/_collection.toml",
                include_str!("theme_sample/collection.toml"),
            ),
            ("posts/index.typ", include_str!("theme_sample/posts.typ")),
        ] {
            files.insert(format!("{dir}/{path}"), text.into());
        }
        for n in 1..=3 {
            let text = include_str!("theme_sample/post.typ").replace("{n}", &n.to_string());
            files.insert(format!("{dir}/posts/post-{n}.typ"), text);
        }
    }
    for (path, text) in files {
        let path = root.join(path);
        path.parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(&path, text))
            .map_err(|err| format!("cannot write the sample site: {err}"))?;
    }
    Ok(())
}

/// Builds the sample site and reports its problems and those of its HTML.
fn build_sample(
    root: &Path,
    theme: &Theme,
    options: Map<String, Value>,
    offline: bool,
    report: &mut Report,
) -> Result<(), String> {
    write_sample(root, theme, options, &report.languages)?;
    let options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        offline,
        ..SiteOptions::default()
    };
    let site = match Site::load(root, &options) {
        Ok(site) => site,
        Err(err) => {
            report
                .errors
                .extend(err.to_string().lines().map(Diagnostic::error));
            return Ok(());
        }
    };
    let build = site.build();
    report.errors.extend(build.errors);
    // The theme's own compatibility warnings are in the report already.
    for warning in build.warnings {
        if !report.warnings.contains(&warning) {
            report.warnings.push(warning);
        }
    }
    // Problem → the pages with it: most come from a template all pages use.
    let mut problems: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for file in build.output.iter().flat_map(|output| output.files.values()) {
        if let OutputFile::Page { url, html } = file {
            report.pages += 1;
            for problem in html_problems(html) {
                problems.entry(problem).or_default().push(url.clone());
            }
        }
    }
    for (problem, pages) in problems {
        let others = match pages.len() - 1 {
            0 => String::new(),
            1 => " and 1 other page".to_owned(),
            n => format!(" and {n} other pages"),
        };
        report.errors.push(Diagnostic::error(format!(
            "invalid HTML: {problem}, on {}{others}",
            pages[0]
        )));
    }
    Ok(())
}

/// html5ever's message, with a tag instead of its internal description.
fn describe_parse_error(error: &str) -> String {
    static TAG: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"kind: (Start|End)Tag, name: Atom\(\\?'([^'\\]+)").expect("valid")
    });
    match TAG.captures(error) {
        Some(tag) if &tag[1] == "End" => {
            format!("`</{}>` does not close an open element there", &tag[2])
        }
        Some(tag) => format!("`<{}>` is not allowed where it is", &tag[2]),
        None => error.to_owned(),
    }
}

/// What a browser has to repair in a page, and ids used twice.
pub fn html_problems(html: &str) -> BTreeSet<String> {
    let options = ParseOpts {
        tree_builder: TreeBuilderOpts {
            exact_errors: true,
            ..TreeBuilderOpts::default()
        },
        ..ParseOpts::default()
    };
    let document =
        html5ever::parse_document(HtmlTreeSink::new(Html::new_document()), options).one(html);
    let mut problems: BTreeSet<String> = document
        .errors
        .iter()
        .map(|error| describe_parse_error(error))
        .collect();
    let mut ids = BTreeSet::new();
    for element in document.select(&Selector::parse("[id]").expect("valid selector")) {
        let id = element.value().attr("id").unwrap_or_default();
        if !ids.insert(id) {
            problems.insert(format!("the id `{id}` is used more than once"));
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_html_and_double_ids_are_found() {
        let page = |body: &str| {
            format!("<!doctype html><html><head><title>t</title></head><body>{body}</body></html>")
        };
        assert!(html_problems(&page("<p id=\"a\">x</p>")).is_empty());
        assert_eq!(
            html_problems(&page("<p id=\"a\">x</p><p id=\"a\">y</p>")).len(),
            1
        );
        let problems: Vec<String> =
            html_problems(&page("<div><p>x</div></section><table><div></div></table>"))
                .into_iter()
                .collect();
        assert!(
            problems
                .iter()
                .any(|p| p.starts_with("`</section>` does not close")),
            "{problems:?}"
        );
        assert!(
            problems
                .iter()
                .any(|p| p.starts_with("`<div>` is not allowed")),
            "{problems:?}"
        );
    }

    #[test]
    fn required_settings_get_sample_values() {
        let schema = |text: &str| {
            let table: toml::Table = toml::from_str(text).unwrap();
            Schema::parse(&table, &[]).unwrap()
        };
        let options = sample_options(&schema(
            "a = { type = \"string\", required = true, min = 10 }\n\
             b = { type = \"int\", required = true, max = -3 }\n\
             c = { type = \"list\", items = \"url\", required = true, min = 2 }\n\
             d = \"bool\"\n",
        ))
        .unwrap();
        assert_eq!(options.len(), 3);
        assert_eq!(options["b"], -3);
        let err = sample_options(&schema(
            "code = { type = \"string\", required = true, pattern = \"^[0-9]+$\" }\n",
        ));
        assert_eq!(err.unwrap_err(), "code");
    }
}
