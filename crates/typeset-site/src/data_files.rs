//! Data files: `data/team.toml` of the site and its themes, read by name
//! (`team`) in pages (`data-file("team")`), templates (`data.team`) and
//! scripts (`import team from "typeset/data/team"`).
//!
//! - TOML, JSON, YAML and CSV (a dictionary per row, by the names in the
//!   first row; every value a text). Other files in `data/` are not data
//!   files, nor are hidden ones.
//! - A site's file takes the place of a theme's with the same name,
//!   whatever the formats; nothing is merged.
//! - Every file is read and checked when the site is loaded, so a mistake is
//!   shown at its line even if no page reads the file.
//!
//! - `data/team.schema.toml` is the schema of the data file `team`, in any of
//!   the folders ([`crate::content_schema`]): of the file's fields, or if the
//!   file is a list, of each item's. In a CSV file, numbers and `true` become
//!   what the schema says, and an empty cell is no value.
//!
//! Pages read the file itself through Typst's functions; templates and scripts
//! get [`DataFile::value`]. Both come from the same parsers. With a schema, pages
//! get the checked data too, as JSON with Typst's dates.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use minijinja::value::{Enumerator, Object, ObjectRepr, Serde};
use rayon::prelude::*;
use serde::de::{
    DeserializeSeed, Deserializer, Error as _, IgnoredAny, MapAccess, SeqAccess, Visitor,
};
use serde_json::Value as Json;

use crate::content_schema::{ContentSchema, image_exists};
use crate::schema::{
    Checked, Context, Issue, Kind, Schema, TargetCheck, json_from_toml, line_column, locate,
};
use crate::site::slash_path;
use crate::theme::Theme;

/// The folder of data files, in a site and in a theme.
pub const DATA_DIR: &str = "data";

/// The formats of data files, by extension.
const EXTENSIONS: [&str; 5] = ["toml", "json", "yaml", "yml", "csv"];

/// The end of a schema's file name.
const SCHEMA_SUFFIX: &str = ".schema.toml";

/// A file with its warnings, or its errors.
type Read = Result<(DataFile, Vec<String>), Vec<String>>;

/// One data file.
#[derive(Debug, Clone)]
pub struct DataFile {
    pub extension: String,
    /// Relative to the site root: `themes/docs/data/team.toml`.
    pub path: PathBuf,
    /// The contents, checked against the schema; dates of TOML as ISO 8601
    /// text.
    pub value: Arc<Json>,
    schema: Option<Arc<ContentSchema>>,
    /// The TOML file, which has dates.
    original: Option<Arc<toml::Value>>,
    /// With a schema, what pages read: `value` as JSON, with Typst's dates.
    for_typst: Option<Arc<str>>,
    hash: blake3::Hash,
    /// The contents for templates, made once for all pages.
    template: OnceLock<minijinja::Value>,
}

impl DataFile {
    /// The contents as pages read them, as JSON with Typst's dates.
    pub(crate) fn typst_value(&self) -> Json {
        match &self.for_typst {
            Some(text) => serde_json::from_str(text).unwrap_or_default(),
            None => typst_value(&self.value, self.original.as_deref(), &|_| None),
        }
    }

    /// Where the value at `path` is written, or the closest one around it.
    pub(crate) fn place(&self, root: &Path, path: &[String]) -> Option<(usize, usize)> {
        let text = fs::read_to_string(root.join(&self.path)).ok()?;
        place(&self.extension, &text, path)
    }
}

/// The data files of a site, by name: `team`, `org/units`.
#[derive(Debug, Clone, Default)]
pub struct DataFiles {
    files: BTreeMap<String, DataFile>,
    /// Uses of deprecated and renamed fields, with their places.
    pub warnings: Vec<String>,
}

/// The files of `data/`, found but not read: by name, extension and path.
#[derive(Default)]
struct Found {
    files: BTreeMap<String, (String, PathBuf)>,
    schemas: BTreeMap<String, PathBuf>,
}

impl DataFiles {
    /// Reads the data files of the site at `root` and of its theme. Reports
    /// every broken file, as `<file>:<line>:<column>: <message>` where
    /// the place is known.
    pub fn load(root: &Path, theme: Option<&Theme>) -> Result<Self, Vec<String>> {
        let mut errors = Vec::new();
        // The farthest theme first: a later folder's file wins.
        let mut layers: Vec<PathBuf> = theme
            .map(Theme::dirs)
            .unwrap_or_default()
            .into_iter()
            .rev()
            .map(|dir| dir.join(DATA_DIR))
            .collect();
        layers.push(PathBuf::from(DATA_DIR));
        let mut found = BTreeMap::new();
        let mut schemas = BTreeMap::new();
        for layer in layers {
            let mut own = Found::default();
            find(root, &layer, "", &mut own, &mut errors);
            found.extend(own.files);
            // A theme's schema may wait for the site's file.
            if layer == Path::new(DATA_DIR) {
                for (name, path) in &own.schemas {
                    if !found.contains_key(name) {
                        errors.push(format!(
                            "`{}`: there is no data file `{name}` for this schema",
                            slash_path(path)
                        ));
                    }
                }
            }
            schemas.extend(own.schemas);
        }
        let themes = theme.map(Theme::dirs).unwrap_or_default();
        let images = |image: &str| image_exists(root, &themes, None, image);
        let schemas: BTreeMap<String, Arc<ContentSchema>> = schemas
            .into_iter()
            .filter_map(|(name, path)| {
                let what = format!("while reading schema `{}`", slash_path(&path));
                let loaded = typeset_html::guard::catch(&what, || read_schema(root, &path))
                    .unwrap_or_else(|crash| {
                        Err(vec![format!("{crash}; {}", typeset_html::guard::REPORT)])
                    });
                match loaded {
                    Ok(schema) => Some((name, Arc::new(schema))),
                    Err(messages) => {
                        errors.extend(messages);
                        None
                    }
                }
            })
            .collect();
        // `data.org` in a template is either the file or the folder.
        for name in found.keys() {
            let mut folder = name.as_str();
            while let Some((parent, _)) = folder.rsplit_once('/') {
                if let Some((_, path)) = found.get(parent) {
                    errors.push(format!(
                        "`{}` and the folder of `{}` have the same name; rename one of them",
                        slash_path(path),
                        slash_path(&found[name].1),
                    ));
                }
                folder = parent;
            }
        }
        let read: Vec<(String, Read)> = found
            .into_par_iter()
            .map(|(name, (extension, path))| {
                let schema = schemas.get(&name).cloned();
                let what = format!("while reading data file `{}`", slash_path(&path));
                let file = typeset_html::guard::catch(&what, || {
                    read(root, extension, path, schema, &images)
                })
                .unwrap_or_else(|crash| {
                    Err(vec![format!("{crash}; {}", typeset_html::guard::REPORT)])
                });
                (name, file)
            })
            .collect();
        let mut files = BTreeMap::new();
        let mut warnings = Vec::new();
        for (name, file) in read {
            match file {
                Ok((file, more)) => {
                    files.insert(name, file);
                    warnings.extend(more);
                }
                Err(messages) => errors.extend(messages),
            }
        }
        if errors.is_empty() {
            Ok(Self { files, warnings })
        } else {
            Err(errors)
        }
    }

    pub(crate) fn get(&self, name: &str) -> Option<&DataFile> {
        self.files.get(name)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &DataFile)> {
        self.files.iter().map(|(name, file)| (name.as_str(), file))
    }

    /// For [`typeset_typst::EnvironmentOptions::data_files`].
    pub(crate) fn for_typst(&self) -> Vec<typeset_typst::DataFile> {
        self.iter()
            .map(|(name, file)| typeset_typst::DataFile {
                name: name.to_owned(),
                extension: match file.for_typst {
                    Some(_) => "json".into(),
                    None => file.extension.clone(),
                },
                path: file.path.clone(),
                contents: file.for_typst.clone(),
            })
            .collect()
    }

    /// The schemas of the files that have one.
    pub(crate) fn schemas(&self) -> impl Iterator<Item = &ContentSchema> {
        self.files
            .values()
            .filter_map(|file| file.schema.as_deref())
    }

    /// The TypeScript types of the files that have a schema.
    pub(crate) fn typescript(&self) -> BTreeMap<String, String> {
        self.iter()
            .filter_map(|(name, file)| {
                let fields = file.schema.as_ref()?.typescript(0);
                let kind = match *file.value {
                    Json::Array(_) => format!("readonly ({fields})[]"),
                    _ => fields,
                };
                Some((name.to_owned(), kind))
            })
            .collect()
    }

    /// Checks the references in the files; each problem with its place.
    pub(crate) fn check_targets(&self, root: &Path, target: &TargetCheck<'_>) -> Vec<String> {
        let mut errors = Vec::new();
        for file in self.files.values() {
            let Some(schema) = &file.schema else { continue };
            if schema.schema.targets().is_empty() {
                continue;
            }
            let context = || Context {
                target: Some(target),
                ..Context::default()
            };
            // Everything else was checked when the file was read.
            let checked = check(schema, &file.value, &context);
            if !checked.errors.is_empty() {
                let data = fs::read(root.join(&file.path)).unwrap_or_default();
                let text = String::from_utf8_lossy(&data);
                errors.extend(describe(
                    &checked.errors,
                    &file.extension,
                    &file.path,
                    &text,
                ));
            }
        }
        errors
    }

    /// The values of the field `key` of the items at `path`: a data file's
    /// name, then the fields on the way to the list (`team.members`). The
    /// items of a table are named by their keys.
    pub(crate) fn names(&self, path: &str, key: &str) -> Result<BTreeSet<String>, String> {
        // The longest file name: it may have dots.
        let dots = path.match_indices('.').map(|(i, _)| i);
        let (file, rest) = std::iter::once(path.len())
            .chain(dots.collect::<Vec<_>>().into_iter().rev())
            .find_map(|end| Some((self.files.get(&path[..end])?, &path[end..])))
            .ok_or_else(|| {
                let name = path.split('.').next().unwrap_or(path);
                let known: Vec<&str> = self.files.keys().map(String::as_str).collect();
                format!(
                    "there is no data file `{name}`{}",
                    crate::schema::suggestion(name, &known)
                )
            })?;
        let mut value = file.value.as_ref();
        for name in rest.split('.').skip(1) {
            value = value
                .get(name)
                .ok_or_else(|| format!("there is no `{name}` in the data `{path}`"))?;
        }
        match value {
            Json::Array(items) => Ok(items
                .iter()
                .filter_map(|item| match item.get(key)? {
                    Json::String(text) => Some(text.clone()),
                    Json::Number(number) => Some(number.to_string()),
                    _ => None,
                })
                .collect()),
            Json::Object(items) => Ok(items.keys().cloned().collect()),
            _ => Err(format!("the data `{path}` is not a list")),
        }
    }

    /// A hash of the file or folder `name`, as a template sees it; `None` if
    /// there is neither. The folder `""` has every file.
    pub(crate) fn hash(&self, name: &str) -> Option<blake3::Hash> {
        if let Some(file) = self.files.get(name) {
            return Some(file.hash);
        }
        let mut hasher = blake3::Hasher::new();
        let mut any = false;
        for (inside, file) in self.inside(name) {
            any = true;
            hasher.update(inside.as_bytes());
            hasher.update(b"\0");
            hasher.update(file.hash.as_bytes());
        }
        any.then(|| hasher.finalize())
    }

    /// The files below the folder `name`, by the rest of their names.
    fn inside<'a>(&'a self, name: &'a str) -> impl Iterator<Item = (&'a str, &'a DataFile)> {
        self.iter().filter_map(move |(path, file)| {
            if name.is_empty() {
                return Some((path, file));
            }
            Some((path.strip_prefix(name)?.strip_prefix('/')?, file))
        })
    }
}

/// The data files below `layer` (relative to `root`), by name: extension and
/// path.
fn find(root: &Path, layer: &Path, folder: &str, found: &mut Found, errors: &mut Vec<String>) {
    let dir = layer.join(folder);
    let entries = match fs::read_dir(root.join(&dir)) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return,
        Err(err) => return errors.push(format!("`{}`: cannot read: {err}", slash_path(&dir))),
    };
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| !name.starts_with('.'))
        .collect();
    names.sort();
    for file in names {
        let inner = if folder.is_empty() {
            file.clone()
        } else {
            format!("{folder}/{file}")
        };
        let path = layer.join(&inner);
        if root.join(&path).is_dir() {
            find(root, layer, &inner, found, errors);
            continue;
        }
        if let Some(name) = inner.strip_suffix(SCHEMA_SUFFIX) {
            found.schemas.insert(name.to_owned(), path);
            continue;
        }
        let Some((name, extension)) = inner
            .rsplit_once('.')
            .filter(|(_, extension)| EXTENSIONS.contains(extension))
        else {
            continue;
        };
        if let Some((_, other)) = found.files.get(name) {
            errors.push(format!(
                "`{}` and `{}` are both the data file `{name}`; keep one of them",
                slash_path(other),
                slash_path(&path)
            ));
            continue;
        }
        found
            .files
            .insert(name.to_owned(), (extension.to_owned(), path));
    }
}

/// Reads the schema at `path`.
fn read_schema(root: &Path, path: &Path) -> Result<ContentSchema, Vec<String>> {
    let file = slash_path(path);
    let text =
        fs::read_to_string(root.join(path)).map_err(|err| vec![format!("`{file}`: {err}")])?;
    let table = toml::from_str::<toml::Table>(&text).map_err(|err| {
        let at = err.span().map(|span| line_column(&text, span.start));
        let message = err.message().to_owned();
        vec![Problem { at, message }.describe(&file)]
    })?;
    ContentSchema::parse(&table).map_err(|issues| describe(&issues, "toml", path, &text))
}

/// Reads a data file and checks it; with it, its warnings.
fn read(
    root: &Path,
    extension: String,
    path: PathBuf,
    schema: Option<Arc<ContentSchema>>,
    image_exists: &(dyn Fn(&str) -> bool + Sync),
) -> Read {
    let shown = slash_path(&path);
    let data = fs::read(root.join(&path)).map_err(|err| vec![format!("`{shown}`: {err}")])?;
    let (mut value, dates) =
        parse(&extension, &data).map_err(|problem| vec![problem.describe(&shown)])?;
    let mut warnings = Vec::new();
    let mut for_typst = None;
    if let Some(schema) = &schema {
        if extension == "csv" {
            convert_cells(&mut value, &schema.schema);
        }
        let context = || Context {
            image_exists: Some(image_exists),
            ..Context::default()
        };
        let checked = check(schema, &value, &context);
        let text = String::from_utf8_lossy(&data);
        if !checked.errors.is_empty() {
            return Err(describe(&checked.errors, &extension, &path, &text));
        }
        warnings = describe(&checked.warnings, &extension, &path, &text);
        value = checked.value;
        for_typst = Some(
            typst_value(&value, dates.as_ref(), &|name| {
                schema.schema.field(name).map(|field| &field.kind)
            })
            .to_string()
            .into(),
        );
    }
    let file = DataFile {
        hash: blake3::hash(value.to_string().as_bytes()),
        value: Arc::new(value),
        schema,
        original: dates.map(Arc::new),
        for_typst,
        extension,
        path,
        template: OnceLock::new(),
    };
    Ok((file, warnings))
}

/// A file's contents checked against its schema.
struct CheckedFile {
    value: Json,
    errors: Vec<Issue>,
    warnings: Vec<Issue>,
}

/// Checks a table, or each item of a list.
fn check<'a>(
    schema: &ContentSchema,
    value: &Json,
    context: &dyn Fn() -> Context<'a>,
) -> CheckedFile {
    let table = |fields: &serde_json::Map<String, Json>| -> Checked {
        schema.check(fields, &|_| false, context())
    };
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let value = match value {
        Json::Object(fields) => {
            let checked = table(fields);
            errors = checked.errors;
            warnings = checked.warnings;
            Json::Object(checked.value)
        }
        Json::Array(items) => Json::Array(
            items
                .iter()
                .enumerate()
                .map(|(i, item)| {
                    let inside = |mut issue: Issue| {
                        issue.path.insert(0, i.to_string());
                        issue
                    };
                    let Some(fields) = item.as_object() else {
                        errors.push(inside(Issue {
                            path: Vec::new(),
                            message: "the schema is for a list of tables".into(),
                        }));
                        return Json::Null;
                    };
                    let checked = table(fields);
                    errors.extend(checked.errors.into_iter().map(inside));
                    warnings.extend(checked.warnings.into_iter().map(inside));
                    Json::Object(checked.value)
                })
                .collect(),
        ),
        other => {
            errors.push(Issue {
                path: Vec::new(),
                message: "the schema is for a table, or a list of tables".into(),
            });
            other.clone()
        }
    };
    CheckedFile {
        value,
        errors,
        warnings,
    }
}

/// Problems of a file as messages with their lines.
fn describe(issues: &[Issue], extension: &str, path: &Path, text: &str) -> Vec<String> {
    let file = slash_path(path);
    issues
        .iter()
        .map(|issue| {
            Problem {
                at: place(extension, text, &issue.path),
                message: issue.to_string(),
            }
            .describe(&file)
        })
        .collect()
}

/// Gives the cells of a CSV file the types of the schema where they fit; an
/// empty cell is no value.
fn convert_cells(rows: &mut Json, schema: &Schema) {
    let fields = rows
        .as_array_mut()
        .into_iter()
        .flatten()
        .filter_map(Json::as_object_mut)
        .flatten();
    for (name, cell) in fields {
        let Some(text) = cell.as_str() else { continue };
        let Some(field) = schema.field(name) else {
            continue;
        };
        let text = text.trim();
        let converted = match field.kind {
            _ if text.is_empty() => Some(Json::Null),
            Kind::Int { .. } => text.parse::<i64>().ok().map(Json::from),
            Kind::Float { .. } => text
                .parse::<f64>()
                .ok()
                .and_then(serde_json::Number::from_f64)
                .map(Json::Number),
            Kind::Bool => text.parse::<bool>().ok().map(Json::from),
            _ => None,
        };
        if let Some(converted) = converted {
            *cell = converted;
        }
    }
}

/// `value` with Typst's dates ([`typeset_typst::DATE_KEY`]): where `kinds`
/// (the types of the fields here) says so, or where the TOML file
/// (`original`) has one.
fn typst_value<'a>(
    value: &Json,
    original: Option<&toml::Value>,
    kinds: &dyn Fn(&str) -> Option<&'a Kind>,
) -> Json {
    fn of_kind(value: &Json, original: Option<&toml::Value>, kind: Option<&Kind>) -> Json {
        let is_date = matches!(original, Some(toml::Value::Datetime(_)))
            || matches!(kind, Some(Kind::Date | Kind::Datetime));
        if let (true, Json::String(text)) = (is_date, value) {
            return date(text).unwrap_or_else(|| value.clone());
        }
        match kind {
            Some(Kind::List { items, .. }) => typst_value(value, original, &|_| Some(items)),
            Some(Kind::Object(schema)) => typst_value(value, original, &|name| {
                schema.field(name).map(|field| &field.kind)
            }),
            _ => typst_value(value, original, &|_| None),
        }
    }
    match value {
        Json::Array(items) => items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let original = original.and_then(|list| list.get(i));
                match item {
                    // The rows of a file that is a list.
                    Json::Object(_) if kinds("").is_none() => typst_value(item, original, kinds),
                    _ => of_kind(item, original, kinds("")),
                }
            })
            .collect(),
        Json::Object(fields) => fields
            .iter()
            .map(|(name, value)| {
                let original = original.and_then(|table| table.get(name));
                (name.clone(), of_kind(value, original, kinds(name)))
            })
            .collect::<serde_json::Map<_, _>>()
            .into(),
        other => other.clone(),
    }
}

/// A date or time as Typst reads it, which has neither time zones nor
/// fractions of seconds.
fn date(text: &str) -> Option<Json> {
    date_text(text).map(|text| serde_json::json!({ typeset_typst::DATE_KEY: text }))
}

/// The text of [`date`]: `2026-12-01`, `2026-12-01T09:30:00` or `09:30:00`.
pub(crate) fn date_text(text: &str) -> Option<String> {
    let parsed = text.parse::<toml::value::Datetime>().ok()?;
    let time = parsed.time.map(|time| {
        format!(
            "{:02}:{:02}:{:02}",
            time.hour,
            time.minute,
            time.second.unwrap_or_default()
        )
    });
    match (parsed.date, time) {
        (Some(date), Some(time)) => Some(format!("{date}T{time}")),
        (Some(date), None) => Some(date.to_string()),
        (None, time) => time,
    }
}

/// The line and column where the value at `path` is written, or the closest
/// one around it.
fn place(extension: &str, text: &str, path: &[String]) -> Option<(usize, usize)> {
    match extension {
        "toml" => locate(text, path),
        "csv" => {
            let row: usize = path.first()?.parse().ok()?;
            let mut reader = csv::Reader::from_reader(text.as_bytes());
            let record = reader.records().nth(row)?.ok()?;
            Some((usize::try_from(record.position()?.line()).ok()?, 1))
        }
        "json" => (0..=path.len()).rev().find_map(|depth| {
            let err = Seek {
                path: &path[..depth],
                read: false,
            }
            .deserialize(&mut serde_json::Deserializer::from_str(text))
            .err()?;
            // The column counts the bytes read before the value.
            let line = text.lines().nth(err.line().checked_sub(1)?)?;
            let before = line.get(..err.column()).unwrap_or(line);
            err.to_string()
                .starts_with(HERE)
                .then(|| (err.line(), before.chars().count() + 1))
        }),
        _ => (0..=path.len()).rev().find_map(|depth| {
            let err = Seek {
                path: &path[..depth],
                read: true,
            }
            .deserialize(serde_yaml::Deserializer::from_str(text))
            .err()?;
            let at = err.location()?;
            err.to_string()
                .contains(HERE)
                .then(|| (at.line(), at.column()))
        }),
    }
}

/// The error [`Seek`] stops with.
const HERE: &str = "the value is here";

/// Goes to the value at `path` and stops there with an error: the parsers of
/// JSON and YAML say where a value is only in their errors.
struct Seek<'a> {
    path: &'a [String],
    /// Stop in the value, not before it: YAML's errors are placed at the
    /// start of the value that is being read.
    read: bool,
}

impl<'de> DeserializeSeed<'de> for Seek<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, from: D) -> Result<(), D::Error> {
        if self.path.is_empty() && !self.read {
            return Err(D::Error::custom(HERE));
        }
        from.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Seek<'_> {
    type Value = ();

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(HERE)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let Some((name, path)) = self.path.split_first() else {
            return Err(A::Error::custom(HERE));
        };
        while let Some(key) = map.next_key::<String>()? {
            if key == *name {
                return map.next_value_seed(Seek { path, ..self });
            }
            map.next_value::<IgnoredAny>()?;
        }
        Ok(())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<(), A::Error> {
        let Some((index, path)) = self.path.split_first() else {
            return Err(A::Error::custom(HERE));
        };
        let Ok(index) = index.parse::<usize>() else {
            return Ok(());
        };
        for _ in 0..index {
            if items.next_element::<IgnoredAny>()?.is_none() {
                return Ok(());
            }
        }
        items.next_element_seed(Seek { path, ..self }).map(|_| ())
    }
}

/// A mistake in a data file, with its line and column if known.
#[derive(Debug)]
struct Problem {
    at: Option<(usize, usize)>,
    message: String,
}

impl Problem {
    fn describe(&self, file: &str) -> String {
        match self.at {
            Some((line, column)) => format!("{file}:{line}:{column}: {}", self.message),
            None => format!("`{file}`: {}", self.message),
        }
    }
}

/// The contents as JSON, and as TOML if they are: JSON has no dates.
fn parse(extension: &str, data: &[u8]) -> Result<(Json, Option<toml::Value>), Problem> {
    let text = std::str::from_utf8(data).map_err(|err| {
        let line = data[..err.valid_up_to()]
            .iter()
            .filter(|&&byte| byte == b'\n')
            .count()
            + 1;
        Problem {
            at: None,
            message: format!("line {line} is not UTF-8 text; save the file as UTF-8"),
        }
    })?;
    match extension {
        "toml" => toml::from_str::<toml::Table>(text)
            .map(|table| {
                let table = toml::Value::Table(table);
                (json_from_toml(&table), Some(table))
            })
            .map_err(|err| Problem {
                at: err.span().map(|span| line_column(text, span.start)),
                message: err.message().to_owned(),
            }),
        "json" => serde_json::from_str(text)
            .map(|json| (json, None))
            .map_err(|err| {
                // The message ends with the place: ` at line 2 column 3`.
                let message = err.to_string();
                Problem {
                    at: Some((err.line(), err.column().max(1))),
                    message: message
                        .rsplit_once(" at line ")
                        .map_or(message.clone(), |(message, _)| message.to_owned()),
                }
            }),
        "csv" => rows(text).map(|rows| (rows, None)),
        _ => serde_yaml::from_str(text)
            .map(|yaml| (yaml, None))
            .map_err(|err| {
                let message = err.to_string();
                Problem {
                    at: err.location().map(|at| (at.line(), at.column())),
                    message: message
                        .rsplit_once(" at line ")
                        .map_or(message.clone(), |(message, _)| message.to_owned()),
                }
            }),
    }
}

/// A CSV file as an array of objects, every value a text.
fn rows(text: &str) -> Result<Json, Problem> {
    let mut reader = csv::Reader::from_reader(text.as_bytes());
    let problem = |err: csv::Error| Problem {
        at: err
            .position()
            .map(|at| (usize::try_from(at.line()).unwrap_or(1).max(1), 1)),
        message: match err.kind() {
            csv::ErrorKind::UnequalLengths {
                expected_len, len, ..
            } => format!("this row has {len} values, the first row {expected_len}"),
            _ => err.to_string(),
        },
    };
    let headers = reader.headers().map_err(problem)?.clone();
    for (i, name) in headers.iter().enumerate() {
        if headers.iter().take(i).any(|earlier| earlier == name) {
            return Err(Problem {
                at: Some((1, 1)),
                message: format!("two columns are named `{name}`"),
            });
        }
    }
    reader
        .records()
        .map(|row| {
            let row = row.map_err(problem)?;
            Ok(Json::Object(
                headers
                    .iter()
                    .zip(&row)
                    .map(|(name, value)| (name.to_owned(), value.into()))
                    .collect(),
            ))
        })
        .collect::<Result<_, _>>()
        .map(Json::Array)
}

/// What a template read of `data`: the names of files and folders.
pub(crate) type Used = Arc<Mutex<BTreeSet<String>>>;

/// `data` in templates, for one page: the files by name, folders as objects.
/// Notes what the template reads, so that `typeset dev` renders a page again
/// only if that changed ([`crate::reuse`]).
#[derive(Debug)]
pub(crate) struct TemplateData {
    files: Arc<DataFiles>,
    /// The folder this is; `""` for `data/`.
    folder: String,
    used: Used,
}

impl TemplateData {
    pub(crate) fn new(files: Arc<DataFiles>, used: Used) -> Self {
        Self {
            files,
            folder: String::new(),
            used,
        }
    }

    fn note(&self, name: &str) {
        self.used
            .lock()
            .expect("not poisoned")
            .insert(name.to_owned());
    }
}

impl Object for TemplateData {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Map
    }

    fn get_value(self: &Arc<Self>, key: &minijinja::Value) -> Option<minijinja::Value> {
        let key = key.as_str()?;
        let name = if self.folder.is_empty() {
            key.to_owned()
        } else {
            format!("{}/{key}", self.folder)
        };
        if let Some(file) = self.files.files.get(&name) {
            self.note(&name);
            let value = || minijinja::Value::from(Serde(file.value.as_ref()));
            return Some(file.template.get_or_init(value).clone());
        }
        if self.files.inside(&name).next().is_some() {
            return Some(minijinja::Value::from_object(Self {
                files: self.files.clone(),
                folder: name,
                used: self.used.clone(),
            }));
        }
        // Looked for and not there: it may be there next time.
        self.note(&name);
        None
    }

    fn enumerate(self: &Arc<Self>) -> Enumerator {
        self.note(&self.folder);
        let mut names: Vec<String> = self
            .files
            .inside(&self.folder)
            .map(|(name, _)| name.split('/').next().unwrap_or(name).to_owned())
            .collect();
        names.dedup();
        Enumerator::Values(names.into_iter().map(minijinja::Value::from).collect())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn site(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let path = dir.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        dir
    }

    fn errors(files: &[(&str, &str)]) -> Vec<String> {
        DataFiles::load(site(files).path(), None).unwrap_err()
    }

    #[test]
    fn every_format_is_read() {
        let dir = site(&[
            (
                "data/a.toml",
                "b = 1\na = 2024-03-01\n[t]\nx = [1.5, true]\n",
            ),
            ("data/org/b.json", "{\"z\": null, \"a\": [1, \"x\"]}"),
            ("data/org/c.yaml", "- x: 1\n  y: evet\n"),
            ("data/d.yml", "k: [a, b]\n"),
            ("data/e.csv", "ad,rol\nAyşe,\"a, b\"\nAli,3\n"),
            ("data/README.md", "not data"),
            ("data/.hidden.toml", "also not ="),
        ]);
        let data = DataFiles::load(dir.path(), None).unwrap();
        let all: BTreeMap<&str, &Json> = data.iter().map(|(n, f)| (n, f.value.as_ref())).collect();
        assert_eq!(
            all,
            BTreeMap::from([
                (
                    "a",
                    &json!({"a": "2024-03-01", "b": 1, "t": {"x": [1.5, true]}})
                ),
                ("org/b", &json!({"z": null, "a": [1, "x"]})),
                ("org/c", &json!([{"x": 1, "y": "evet"}])),
                ("d", &json!({"k": ["a", "b"]})),
                (
                    "e",
                    &json!([{"ad": "Ayşe", "rol": "a, b"}, {"ad": "Ali", "rol": "3"}])
                ),
            ])
        );
    }

    #[test]
    fn mistakes_have_their_place() {
        let found = errors(&[
            ("data/a.toml", "x = 1\ny = \n"),
            ("data/b.json", "{\n  \"x\": 1,\n}"),
            ("data/c.yaml", "a: 1\nb: [1\nc: 2\n"),
            ("data/d.csv", "a,b\n1,2\n3\n"),
            ("data/e.csv", "a,a\n1,2\n"),
        ]);
        assert_eq!(found.len(), 5, "{found:#?}");
        for (message, start) in found.iter().zip([
            "data/a.toml:2:",
            "data/b.json:3:1: trailing comma",
            "data/c.yaml:",
            "data/d.csv:3:1: this row has 1 values, the first row 2",
            "data/e.csv:1:1: two columns are named `a`",
        ]) {
            assert!(message.starts_with(start), "{start}: {message}");
        }
    }

    #[test]
    fn a_name_is_one_file() {
        let found = errors(&[
            ("data/a.toml", ""),
            ("data/a.json", "{}"),
            ("data/org.toml", ""),
            ("data/org/b.toml", ""),
        ]);
        assert_eq!(
            found,
            [
                "`data/a.json` and `data/a.toml` are both the data file `a`; keep one of them",
                "`data/org.toml` and the folder of `data/org/b.toml` have the same name; \
                 rename one of them",
            ]
        );
    }
}
