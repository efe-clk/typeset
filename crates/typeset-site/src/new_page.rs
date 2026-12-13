//! The source of a new page, for `typeset new page` and the admin panel: a
//! draft with the fields the collection's schema requires and values that fit.

use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::config::{Config, LoadOptions};
use crate::content_schema::ContentSchema;
use crate::data_files::DataFiles;
use crate::discover::{COLLECTION_FILE, CONTENT_DIR};
use crate::schema::{Kind, Schema, Target, line_column, locate};
use crate::site::{slash_path, utc_timestamp};

/// How many values a comment lists.
const MOST_VALUES: usize = 12;

/// The source of the new page `page` (below `content/`, without extension),
/// made at `now` (Unix time). `note` is a comment above `draft: true`.
pub fn source(
    root: &Path,
    page: &Path,
    title: &str,
    now: i64,
    note: Option<&str>,
) -> Result<String, String> {
    let date = date(now);
    let fields = fields(root, page, &date)?;
    let title = text(title);
    let note = note.map_or_else(String::new, |note| format!("  // {note}\n"));
    Ok(format!(
        "#metadata((\n  title: {title},\n  date: {date},\n{fields}{note}  draft: true,\n))\
         <frontmatter>\n\n"
    ))
}

/// The day of `seconds` (Unix time) in UTC, in Typst:
/// `datetime(year: 2026, month: 12, day: 1)`.
pub fn date(seconds: i64) -> String {
    let stamp = utc_timestamp(seconds);
    let number = |range: std::ops::Range<usize>| stamp[range].trim_start_matches('0').to_owned();
    format!(
        "datetime(year: {}, month: {}, day: {})",
        number(0..4),
        number(5..7),
        number(8..10)
    )
}

/// The lines of the frontmatter for the new page `page` (below `content/`,
/// without extension), each with its line end; empty if it is in no
/// collection with a schema. `title`, `date` and `draft` are left to the
/// caller. `today` is today in Typst: `datetime(…)`.
pub fn fields(root: &Path, page: &Path, today: &str) -> Result<String, String> {
    let Some(schema) = schema(root, page)? else {
        return Ok(String::new());
    };
    let data = DataFiles::load(root, None).unwrap_or_default();
    let sample = Sample { data: &data, today };
    Ok(schema
        .schema
        .fields
        .iter()
        .filter(|(name, field)| {
            field.required && !["title", "date", "draft"].contains(&name.as_str())
        })
        .map(|(name, field)| {
            let (value, comment) = sample.value(&field.kind);
            let comment = comment.map_or_else(String::new, |comment| format!(" // {comment}"));
            format!("  {}: {value},{comment}\n", key(name))
        })
        .collect())
}

/// The schema of the nearest collection around `page`.
fn schema(root: &Path, page: &Path) -> Result<Option<ContentSchema>, String> {
    // The list page is not one of the collection's pages.
    let name = page.file_name().unwrap_or_default().to_string_lossy();
    if name == "index" || name.starts_with("index.") {
        return Ok(None);
    }
    let folders: Vec<&std::ffi::OsStr> = page
        .parent()
        .into_iter()
        .flat_map(Path::components)
        .filter_map(|part| match part {
            Component::Normal(part) => Some(part),
            _ => None,
        })
        .collect();
    // A broken `site.toml` is for the next build to report.
    let languages = Config::load(root, &LoadOptions::default())
        .map(|config| config.languages)
        .unwrap_or_default();
    let in_language = languages.len() > 1
        && folders.first().is_some_and(|first| {
            languages
                .iter()
                .any(|lang| first.to_str() == Some(lang.as_str()))
        });
    for depth in (0..=folders.len()).rev() {
        let mut candidates = vec![&folders[..depth]];
        // `content/blog/` is also the collection of `content/en/blog/`.
        if in_language && depth > 0 {
            candidates.push(&folders[1..depth]);
        }
        for dirs in candidates {
            let path = Path::new(CONTENT_DIR)
                .join(dirs.iter().collect::<PathBuf>())
                .join(COLLECTION_FILE);
            let Ok(text) = fs::read_to_string(root.join(&path)) else {
                continue;
            };
            let error = |at: Option<(usize, usize)>, message: String| match at {
                Some((line, column)) => {
                    format!("{}:{line}:{column}: {message}", slash_path(&path))
                }
                None => format!("{}: {message}", slash_path(&path)),
            };
            let table: toml::Table = toml::from_str(&text).map_err(|err| {
                let at = err.span().map(|span| line_column(&text, span.start));
                error(at, err.message().to_owned())
            })?;
            let Some(fields) = table.get("schema").and_then(toml::Value::as_table) else {
                return Ok(None);
            };
            return ContentSchema::parse_frontmatter(fields)
                .map(Some)
                .map_err(|issues| {
                    let mut issue = issues[0].clone();
                    issue.path.insert(0, "schema".into());
                    error(locate(&text, &issue.path), issue.to_string())
                });
        }
    }
    Ok(None)
}

struct Sample<'a> {
    data: &'a DataFiles,
    today: &'a str,
}

impl Sample<'_> {
    /// A value in Typst that fits `kind`, and what to say about it.
    fn value(&self, kind: &Kind) -> (String, Option<String>) {
        let plain = |value: &str| (value.to_owned(), None);
        let choice = |values: &[&str]| {
            let mut shown = values[..values.len().min(MOST_VALUES)].join(", ");
            if values.len() > MOST_VALUES {
                shown += ", …";
            }
            (
                text(values.first().copied().unwrap_or_default()),
                Some(format!("one of: {shown}")),
            )
        };
        match kind {
            Kind::String { .. } | Kind::Markup => plain("\"TODO\""),
            Kind::Int { min, max } => {
                let value = 0.max(min.unwrap_or(0)).min(max.unwrap_or(i64::MAX));
                (value.to_string(), range(*min, *max))
            }
            Kind::Float { min, max } => {
                let value = 0f64.max(min.unwrap_or(0.0)).min(max.unwrap_or(f64::MAX));
                (format!("{value:?}"), range(*min, *max))
            }
            Kind::Bool => plain("false"),
            Kind::Color => plain("\"#000000\""),
            Kind::Url => plain("\"https://example.com/\""),
            Kind::Date => plain(self.today),
            Kind::Datetime => (
                self.today.replace(')', ", hour: 12, minute: 0, second: 0)"),
                None,
            ),
            Kind::Enum(values) => choice(&values.iter().map(String::as_str).collect::<Vec<_>>()),
            Kind::Image => (
                "\"\"".into(),
                Some("an image: a file in `assets/`, like \"img/cover.jpg\"".into()),
            ),
            Kind::Ref(Target::Page) => ("\"/\"".into(), Some("the address of a page".into())),
            Kind::Ref(Target::Collection(name)) => (
                "\"\"".into(),
                Some(format!("the name of a page in `{name}`")),
            ),
            Kind::Ref(Target::Data { path, key }) => match self.data.names(path, key) {
                Ok(names) if !names.is_empty() => {
                    choice(&names.iter().map(String::as_str).collect::<Vec<_>>())
                }
                _ => ("\"\"".into(), Some(format!("a `{key}` of `{path}`"))),
            },
            Kind::List { items, min, .. } => {
                let (item, comment) = self.value(items);
                let count = min.unwrap_or(0);
                // A single item needs the comma to be a list.
                let items = format!("{item}, ").repeat(count);
                (format!("({})", items.trim_end()), comment)
            }
            Kind::Object(schema) => (self.object(schema), None),
        }
    }

    fn object(&self, schema: &Schema) -> String {
        let fields: Vec<String> = schema
            .fields
            .iter()
            .filter(|(_, field)| field.required)
            .map(|(name, field)| format!("{}: {}", key(name), self.value(&field.kind).0))
            .collect();
        if fields.is_empty() {
            "(:)".into()
        } else {
            format!("({})", fields.join(", "))
        }
    }
}

/// `1–5`, for a comment.
fn range<T: std::fmt::Display>(min: Option<T>, max: Option<T>) -> Option<String> {
    match (min, max) {
        (Some(min), Some(max)) => Some(format!("{min}–{max}")),
        (Some(min), None) => Some(format!("at least {min}")),
        (None, Some(max)) => Some(format!("at most {max}")),
        (None, None) => None,
    }
}

/// A string in Typst.
fn text(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

/// A dictionary key in Typst: quoted unless it is a name.
fn key(name: &str) -> String {
    let is_name = name.starts_with(|c: char| c.is_alphabetic() || c == '_')
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-');
    if is_name { name.to_owned() } else { text(name) }
}
