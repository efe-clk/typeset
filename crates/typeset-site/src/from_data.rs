//! Pages made from data: `_from_data.toml` in a folder of `content/` makes a
//! page there for each item of a list in a data file.
//!
//! ```toml
//! data = "team"           # data/team.toml; `team.{lang}`: a file per language
//! items = "members"       # the list in it, if the file is not one itself
//! slug = "slug"           # the item's field with the page's address
//! template = "_item.typ"  # the page, which reads the item with `item()`
//! draft = "hidden"        # the item's field that makes the page a draft
//! lang = "lang"           # the item's field with the page's language
//! [filter]                # only items with these values
//! active = true
//! [fields]                # frontmatter field = the item's field
//! title = "name"
//! ```
//!
//! - A field of the item is named by its path (`address.city`); `slug` and the
//!   values of `[fields]` may also be texts with fields in them
//!   (`"{year}-{slug}"`).
//! - Such a page is a page like any other: its [`Source`] has the path it
//!   would have as a file (`content/team/ayse.typ`) and what it is made from
//!   ([`Item`]). `[fields]` wins over the frontmatter of the template.
//! - The items are read when the site is loaded; every mistake in them is
//!   shown at its line in the data file.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Map, Value};
use typeset_typst::FrontmatterKind;

use crate::config::Config;
use crate::data_files::{DataFile, DataFiles, date_text};
use crate::discover::{
    CONTENT_DIR, Content, DiscoverError, FROM_DATA_FILE, MarkedDir, Source, segment,
};
use crate::schema::{line_column, locate, suggestion};
use crate::site::slash_path;

/// The template of a `_from_data.toml` that names none.
const DEFAULT_TEMPLATE: &str = "_item.typ";

/// How many problems of the items of one `_from_data.toml` are shown.
const MOST_PROBLEMS: usize = 20;

/// `_from_data.toml`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FromData {
    /// The data file's name.
    pub data: String,
    /// The path of the list in it.
    pub items: Option<String>,
    /// The item's field with the last part of the page's address, or a text
    /// with fields in it.
    #[serde(default = "default_slug")]
    pub slug: String,
    /// The item's field with the page's language.
    pub lang: Option<String>,
    /// The Typst file of the pages, relative to the folder, or to the site
    /// with a leading `/`.
    #[serde(default = "default_template")]
    pub template: String,
    /// The item's field that makes the page a draft.
    pub draft: Option<String>,
    /// The values an item must have; of a list, one of them.
    #[serde(default)]
    pub filter: toml::Table,
    /// Frontmatter fields, and the item's fields they come from.
    #[serde(default)]
    pub fields: BTreeMap<String, String>,
}

fn default_slug() -> String {
    "slug".into()
}

fn default_template() -> String {
    DEFAULT_TEMPLATE.into()
}

/// What a page made from data is made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// The Typst file of the page, relative to the site root.
    pub template: PathBuf,
    /// The data file, relative to the site root.
    pub data: PathBuf,
    /// What `item()` gives, as JSON with Typst's dates.
    pub(crate) value: Arc<str>,
    /// The frontmatter of `[fields]`.
    pub(crate) frontmatter: Map<String, Value>,
    /// The data file's name, and where in it the item is.
    name: String,
    path: Vec<String>,
    /// Which fields the frontmatter comes from.
    fields: Arc<BTreeMap<String, Field>>,
}

impl Item {
    /// Where the item is written; with `field`, where the value of that
    /// frontmatter field is, or `None` if it does not come from the item.
    pub(crate) fn place(
        &self,
        root: &Path,
        data: &DataFiles,
        field: Option<&[String]>,
    ) -> Option<Place> {
        let mut path = self.path.clone();
        if let Some((name, rest)) = field.and_then(<[String]>::split_first)
            && let Field::Path(field) = self.fields.get(name)?
        {
            path.extend(field.split('.').map(str::to_owned));
            path.extend_from_slice(rest);
        }
        let file = data.get(&self.name)?;
        Some((slash_path(&file.path), file.place(root, &path)))
    }
}

/// A file, with the line and column if they are known.
pub(crate) type Place = (String, Option<(usize, usize)>);

/// `file:line:column`, or the file.
pub(crate) fn shown((file, at): &Place) -> String {
    match at {
        Some((line, column)) => format!("{file}:{line}:{column}"),
        None => file.clone(),
    }
}

/// A value taken from an item.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Field {
    /// A field, by its path.
    Path(String),
    /// A text with fields in it.
    Text(Vec<Part>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    Text(String),
    Field(String),
}

impl Field {
    fn parse(text: &str) -> Result<Self, String> {
        if !text.contains(['{', '}']) {
            return Ok(Self::Path(text.to_owned()));
        }
        let wrong = || format!("`{text}`: write a field of the item as `{{name}}`");
        let mut parts = Vec::new();
        let mut rest = text;
        while let Some((before, after)) = rest.split_once('{') {
            let (name, after) = after.split_once('}').ok_or_else(wrong)?;
            if before.contains('}') || name.is_empty() || name.contains('{') {
                return Err(wrong());
            }
            if !before.is_empty() {
                parts.push(Part::Text(before.to_owned()));
            }
            parts.push(Part::Field(name.to_owned()));
            rest = after;
        }
        if rest.contains('}') {
            return Err(wrong());
        }
        if !rest.is_empty() {
            parts.push(Part::Text(rest.to_owned()));
        }
        Ok(Self::Text(parts))
    }

    /// The names of the fields in it.
    fn names(&self) -> Vec<&str> {
        match self {
            Self::Path(name) => vec![name],
            Self::Text(parts) => parts
                .iter()
                .filter_map(|part| match part {
                    Part::Field(name) => Some(name.as_str()),
                    Part::Text(_) => None,
                })
                .collect(),
        }
    }

    /// The value in `item`; `None` if it has none.
    fn value(&self, item: &Value) -> Result<Option<Value>, String> {
        match self {
            Self::Path(name) => Ok(lookup(item, name).filter(|value| !value.is_null()).cloned()),
            Self::Text(parts) => {
                let mut text = String::new();
                for part in parts {
                    match part {
                        Part::Text(part) => text.push_str(part),
                        Part::Field(name) => match lookup(item, name) {
                            Some(Value::String(value)) if !value.is_empty() => text.push_str(value),
                            Some(value @ (Value::Number(_) | Value::Bool(_))) => {
                                text.push_str(&value.to_string());
                            }
                            None | Some(Value::Null | Value::String(_)) => {
                                return Err(format!("the item has no `{name}`"));
                            }
                            Some(_) => return Err(format!("`{name}` is not a text or a number")),
                        },
                    }
                }
                Ok(Some(Value::String(text)))
            }
        }
    }
}

/// The value at a path like `address.city`; a name may have dots itself.
fn lookup<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    value.get(path).or_else(|| {
        let (name, rest) = path.split_once('.')?;
        lookup(value.get(name)?, rest)
    })
}

/// Adds the pages of every `_from_data.toml` to `content`. Gives warnings, or
/// every mistake.
pub(crate) fn add_pages(
    root: &Path,
    config: &Config,
    content: &mut Content,
    data: &DataFiles,
) -> Result<Vec<String>, Vec<DiscoverError>> {
    if content.from_data.is_empty() {
        return Ok(Vec::new());
    }
    let mut made = Maker {
        root,
        config,
        data,
        files: content.pages.iter().map(|page| page.path.clone()).collect(),
        pages: Vec::new(),
        warnings: Vec::new(),
        errors: Vec::new(),
    };
    for dir in &content.from_data {
        made.folder(dir);
    }
    if !made.errors.is_empty() {
        return Err(made.errors);
    }
    content.pages.append(&mut made.pages);
    content.pages.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(made.warnings)
}

struct Maker<'a> {
    root: &'a Path,
    config: &'a Config,
    data: &'a DataFiles,
    /// The pages with a file of their own.
    files: HashSet<PathBuf>,
    pages: Vec<Source>,
    warnings: Vec<String>,
    errors: Vec<DiscoverError>,
}

/// A mistake in an item: the field it is in, and what is wrong.
type Problem = (Vec<String>, String);

impl<'a> Maker<'a> {
    /// Makes the pages of the `_from_data.toml` in `dir`.
    fn folder(&mut self, dir: &'a MarkedDir) {
        let path = dir.path.join(FROM_DATA_FILE);
        let what = format!("while making pages from `{}`", slash_path(&path));
        if let Err(crash) =
            typeset_html::guard::catch(&what, || self.folder_unguarded(dir, path.clone()))
        {
            self.errors.push(DiscoverError {
                path,
                at: None,
                message: format!("{crash}; {}", typeset_html::guard::REPORT),
            });
        }
    }

    fn folder_unguarded(&mut self, dir: &'a MarkedDir, path: PathBuf) {
        let error = |at, message: String| DiscoverError {
            path: path.clone(),
            at,
            message,
        };
        let text = match std::fs::read_to_string(self.root.join(&path)) {
            Ok(text) => text,
            Err(err) => {
                self.errors
                    .push(error(None, format!("cannot read it: {err}")));
                return;
            }
        };
        let settings: FromData = match toml::from_str(&text) {
            Ok(settings) => settings,
            Err(err) => {
                let at = err.span().map(|span| line_column(&text, span.start));
                self.errors.push(error(at, err.message().to_owned()));
                return;
            }
        };
        // Mistakes in the settings, each at its key.
        let mut wrong: Vec<(Vec<&str>, String)> = Vec::new();

        let template = match self.template(dir, &settings.template) {
            Ok(template) => template,
            Err(message) => {
                wrong.push((vec!["template"], message));
                PathBuf::new()
            }
        };
        let mut parse = |key: Vec<&'static str>, text: &str| match Field::parse(text) {
            Ok(field) => Some(field),
            Err(message) => {
                wrong.push((key, message));
                None
            }
        };
        let slug = parse(vec!["slug"], &settings.slug);
        let mut fields = BTreeMap::new();
        for (name, value) in &settings.fields {
            match Field::parse(value) {
                _ if name == "slug" || name == "lang" => wrong.push((
                    vec!["fields", name],
                    format!("the page's `{name}` is set by `{name}` at the top of this file"),
                )),
                Ok(field) => {
                    fields.insert(name.clone(), field);
                }
                Err(message) => wrong.push((vec!["fields", name], message)),
            }
        }
        if let Some(draft) = &settings.draft {
            if fields.contains_key("draft") {
                wrong.push((vec!["draft"], "`[fields]` has `draft` too".into()));
            }
            fields.insert("draft".into(), Field::Path(draft.clone()));
        }

        let sources = match self.lists(dir, &settings) {
            Ok(sources) => sources,
            Err((key, message)) => {
                wrong.push((vec![key], message));
                Vec::new()
            }
        };
        let items: Vec<&Value> = sources.iter().flat_map(List::items).collect();
        if !items.is_empty() {
            self.unused_names(&path, &text, &items, &slug, &fields, &settings);
        }
        if !wrong.is_empty() {
            for (key, message) in wrong {
                let key: Vec<String> = key.into_iter().map(str::to_owned).collect();
                self.errors.push(error(
                    locate(&text, &key),
                    format!("`{}`: {message}", key.join(".")),
                ));
            }
            return;
        }
        let Some(slug) = slug else { return };

        let shared = Shared {
            dir,
            template,
            slug,
            lang: settings.lang.map(Field::Path),
            filter: settings.filter,
            fields: Arc::new(fields),
        };
        let before = self.pages.len();
        let mut seen = HashMap::new();
        let mut problems = 0;
        for list in &sources {
            for (i, item) in list.items().enumerate() {
                let found = match self.page(&shared, list, i, item) {
                    Ok(None) => continue,
                    Ok(Some(source)) => {
                        let place = |i: usize, list: &List<'_>| {
                            let path = list.path_of(i);
                            (
                                slash_path(&list.file.path),
                                list.file.place(self.root, &path),
                            )
                        };
                        if let Some((first, other)) = seen.insert(source.path.clone(), (i, list)) {
                            let message = format!(
                                "this item and the one at {} would both be the page `{}`; \
                                 give them different slugs",
                                shown(&place(first, other)),
                                slash_path(&source.path)
                            );
                            seen.insert(source.path, (first, other));
                            Err((Vec::new(), message))
                        } else if self.files.contains(&source.path) {
                            Err((
                                Vec::new(),
                                format!(
                                    "this item would be the page `{}`, which is a file",
                                    slash_path(&source.path)
                                ),
                            ))
                        } else {
                            self.pages.push(source);
                            Ok(())
                        }
                    }
                    Err(problem) => Err(problem),
                };
                if let Err((field, message)) = found {
                    problems += 1;
                    if problems <= MOST_PROBLEMS {
                        let mut path = list.path_of(i);
                        path.extend(field);
                        self.errors.push(DiscoverError {
                            path: list.file.path.clone(),
                            at: list.file.place(self.root, &path),
                            message: format!("{message} (from `{}`)", slash_path(&shared.config())),
                        });
                    }
                }
            }
        }
        if problems > MOST_PROBLEMS {
            self.errors.push(error(
                None,
                format!(
                    "{} more items have mistakes like these",
                    problems - MOST_PROBLEMS
                ),
            ));
        }
        if problems == 0 && self.pages.len() == before {
            let why = if items.is_empty() {
                "the data has no items"
            } else {
                "no item passes `[filter]`"
            };
            let key = if items.is_empty() { "data" } else { "filter" };
            let at = locate(&text, &[key.to_owned()]).unwrap_or((1, 1));
            self.warnings.push(format!(
                "{}:{}:{}: {why}, so no pages are made from it",
                slash_path(&path),
                at.0,
                at.1
            ));
        }
    }

    /// Warns about names in the settings that no item has.
    fn unused_names(
        &mut self,
        path: &Path,
        text: &str,
        items: &[&Value],
        slug: &Option<Field>,
        fields: &BTreeMap<String, Field>,
        settings: &FromData,
    ) {
        // What may well be in no item at the moment is only wrong if it looks
        // like another name.
        let mut check = |key: &[&str], name: &str, optional: bool| {
            if items.iter().any(|item| lookup(item, name).is_some()) {
                return;
            }
            let known: Vec<&str> = items[0]
                .as_object()
                .into_iter()
                .flat_map(|item| item.keys().map(String::as_str))
                .collect();
            let suggestion = suggestion(name, &known);
            if optional && suggestion.is_empty() {
                return;
            }
            let key: Vec<String> = key.iter().map(|&part| part.to_owned()).collect();
            let at = locate(text, &key).unwrap_or((1, 1));
            self.warnings.push(format!(
                "{}:{}:{}: `{}`: no item has the field `{name}`{suggestion}",
                slash_path(path),
                at.0,
                at.1,
                key.join(".")
            ));
        };
        for name in slug.iter().flat_map(Field::names) {
            check(&["slug"], name, true);
        }
        for (key, name) in [("lang", &settings.lang), ("draft", &settings.draft)] {
            if let Some(name) = name {
                check(&[key], name, true);
            }
        }
        for name in settings.filter.keys() {
            check(&["filter", name], name, false);
        }
        for (field, value) in fields {
            if field == "draft" && settings.draft.is_some() {
                continue;
            }
            for name in value.names() {
                check(&["fields", field], name, false);
            }
        }
    }

    /// The template's path from the site root.
    fn template(&self, dir: &MarkedDir, name: &str) -> Result<PathBuf, String> {
        let joined = match name.strip_prefix('/') {
            Some(path) => PathBuf::from(path),
            None => dir.path.join(name),
        };
        let mut path = PathBuf::new();
        for part in joined.components() {
            match part {
                Component::Normal(part) => path.push(part),
                Component::ParentDir if path.pop() => {}
                Component::CurDir => {}
                _ => return Err(format!("`{name}` is outside the site")),
            }
        }
        if path.extension().is_none_or(|extension| extension != "typ")
            || !self.root.join(&path).is_file()
        {
            return Err(format!(
                "there is no Typst file `{}`; it is the page of each item, which it reads with \
                 `item()` of `@typeset/web`",
                slash_path(&path)
            ));
        }
        // Like the walk of `content/`: otherwise it is a page itself.
        let hidden = path
            .components()
            .any(|part| part.as_os_str().to_string_lossy().starts_with(['_', '.']));
        if path.starts_with(CONTENT_DIR) && !hidden {
            return Err(format!(
                "`{}` is a page itself; start its name with `_`",
                slash_path(&path)
            ));
        }
        Ok(path)
    }

    /// The lists the settings name: one, or with `{lang}` one per language.
    fn lists(
        &self,
        dir: &MarkedDir,
        settings: &FromData,
    ) -> Result<Vec<List<'a>>, (&'static str, String)> {
        let name = &settings.data;
        let per_lang = name.contains("{lang}");
        if dir.lang.is_some() && (per_lang || settings.lang.is_some()) {
            return Err((
                if per_lang { "data" } else { "lang" },
                "this is a language folder, whose pages are all in its language; put the file \
                 outside of it"
                    .into(),
            ));
        }
        if per_lang && settings.lang.is_some() {
            return Err((
                "lang",
                "`data` has a file per language already (`{lang}`)".into(),
            ));
        }
        let files: Vec<(String, &str)> = if per_lang {
            self.config
                .languages
                .iter()
                .map(|lang| (name.replace("{lang}", lang), lang.as_str()))
                .filter(|(name, _)| self.data.get(name).is_some())
                .collect()
        } else {
            let lang = dir.lang.as_deref().unwrap_or(&self.config.default_lang);
            vec![(name.clone(), lang)]
        };
        let missing = |name: &str| {
            let known: Vec<&str> = self.data.iter().map(|(name, _)| name).collect();
            (
                "data",
                format!("there is no data file `{name}`{}", suggestion(name, &known)),
            )
        };
        if files.is_empty() {
            return Err(missing(name));
        }
        files
            .into_iter()
            .map(|(name, lang)| {
                let Some(file) = self.data.get(&name) else {
                    return Err(missing(&name));
                };
                let mut list = List {
                    path: Vec::new(),
                    value: &file.value,
                    typst: file.typst_value(),
                    file,
                    name,
                    lang: lang.to_owned(),
                };
                for part in settings.items.iter().flat_map(|path| path.split('.')) {
                    let (Some(value), Some(typst)) =
                        (list.value.get(part), list.typst.get_mut(part))
                    else {
                        let known: Vec<&str> = list
                            .value
                            .as_object()
                            .into_iter()
                            .flat_map(|table| table.keys().map(String::as_str))
                            .collect();
                        return Err((
                            "items",
                            format!(
                                "there is no `{part}` in `{}`{}",
                                slash_path(&file.path),
                                suggestion(part, &known)
                            ),
                        ));
                    };
                    list.typst = typst.take();
                    list.value = value;
                    list.path.push(part.to_owned());
                }
                // Items are tables: of a list, or by their names.
                let message = match list.value {
                    Value::Array(items) if items.iter().all(Value::is_object) => return Ok(list),
                    Value::Object(items) if items.values().all(Value::is_object) => {
                        return Ok(list);
                    }
                    Value::Object(table) => {
                        let lists: Vec<String> = table
                            .iter()
                            .filter(|(_, value)| value.is_array())
                            .map(|(name, _)| format!("`{name}`"))
                            .collect();
                        if lists.is_empty() {
                            "there is no list of items here".to_owned()
                        } else {
                            format!(
                                "this is a table, not a list of items; name the list in it with \
                                 `items`: {}",
                                lists.join(", ")
                            )
                        }
                    }
                    _ => "this is not a list of tables".to_owned(),
                };
                let key = if settings.items.is_some() {
                    "items"
                } else {
                    "data"
                };
                Err((key, format!("{message} (`{}`)", slash_path(&file.path))))
            })
            .collect()
    }

    /// The page of item `i`; `None` if the filter leaves it out.
    fn page(
        &self,
        shared: &Shared<'_>,
        list: &List<'_>,
        i: usize,
        item: &Value,
    ) -> Result<Option<Source>, Problem> {
        let here = |message: String| (Vec::new(), message);
        let in_field =
            |name: &str, message: String| (name.split('.').map(str::to_owned).collect(), message);
        let passes = shared
            .filter
            .iter()
            .all(|(name, wanted)| lookup(item, name).is_some_and(|value| matches(value, wanted)));
        if !passes {
            return Ok(None);
        }
        // An item of a table is named by its key.
        let name = list.key(i);
        let slug = match (shared.slug.value(item), name) {
            (Ok(Some(Value::String(slug))), _) if !slug.is_empty() => slug,
            (Ok(Some(Value::Number(slug))), _) => slug.to_string(),
            (Ok(None | Some(Value::String(_))), Some(key)) => key.to_owned(),
            (Ok(None | Some(Value::String(_))), None) => {
                return Err(here(format!(
                    "the item has no `{}`, the last part of its page's address",
                    shared.slug.names().join(", ")
                )));
            }
            (Ok(Some(_)), _) => {
                return Err(in_field(
                    shared.slug.names()[0],
                    "the last part of the page's address must be a text or a number".into(),
                ));
            }
            (Err(message), _) => return Err(here(message)),
        };
        let slug = segment(&slug).map_err(here)?;
        let config = self.config;
        let lang = match &shared.lang {
            None => list.lang.clone(),
            Some(field) => match field.value(item).map_err(here)? {
                None => config.default_lang.clone(),
                Some(Value::String(lang)) if lang.is_empty() => config.default_lang.clone(),
                Some(Value::String(lang)) if config.languages.contains(&lang) => lang,
                Some(lang) => {
                    return Err(in_field(
                        field.names()[0],
                        format!(
                            "{lang} is not one of the site's languages: {}",
                            config.languages.join(", ")
                        ),
                    ));
                }
            },
        };

        let mut frontmatter = Map::new();
        for (name, field) in &*shared.fields {
            let problem = |message: String| match field {
                Field::Path(path) => in_field(path, message),
                Field::Text(_) => here(message),
            };
            let Some(value) = field.value(item).map_err(here)? else {
                continue;
            };
            let kind = typeset_typst::frontmatter_kind(name).or_else(|| {
                config
                    .taxonomies
                    .contains_key(name)
                    .then_some(FrontmatterKind::TextList)
            });
            let value = match kind {
                None => value,
                // An empty cell of a CSV file.
                Some(_) if value == "" => continue,
                Some(kind) => known(kind, value)
                    .map_err(|message| problem(format!("frontmatter field `{name}`: {message}")))?,
            };
            frontmatter.insert(name.clone(), value);
        }

        let mut value = list.typst_item(i).cloned().unwrap_or_default();
        if let (Some(key), Some(fields)) = (name, value.as_object_mut()) {
            fields.entry("slug").or_insert_with(|| key.into());
        }
        // The name a file of the page would have.
        let suffix = if shared.dir.lang.is_none() && lang != config.default_lang {
            format!(".{lang}")
        } else {
            String::new()
        };
        Ok(Some(Source {
            path: shared.dir.path.join(format!("{slug}{suffix}.typ")),
            lang,
            dirs: shared.dir.dirs.clone(),
            name: Some(slug),
            item: Some(Arc::new(Item {
                template: shared.template.clone(),
                data: list.file.path.clone(),
                value: value.to_string().into(),
                frontmatter,
                name: list.name.clone(),
                path: list.path_of(i),
                fields: shared.fields.clone(),
            })),
        }))
    }
}

/// What the pages of one `_from_data.toml` share.
struct Shared<'a> {
    dir: &'a MarkedDir,
    template: PathBuf,
    slug: Field,
    lang: Option<Field>,
    filter: toml::Table,
    fields: Arc<BTreeMap<String, Field>>,
}

impl Shared<'_> {
    fn config(&self) -> PathBuf {
        self.dir.path.join(FROM_DATA_FILE)
    }
}

/// A list of items in a data file.
struct List<'a> {
    file: &'a DataFile,
    name: String,
    /// The language of its pages, unless the items say.
    lang: String,
    /// Where it is in the file.
    path: Vec<String>,
    value: &'a Value,
    /// The same as pages read it.
    typst: Value,
}

impl<'a> List<'a> {
    fn items(&self) -> Box<dyn Iterator<Item = &'a Value> + 'a> {
        match self.value {
            Value::Array(items) => Box::new(items.iter()),
            Value::Object(items) => Box::new(items.values()),
            _ => Box::new(std::iter::empty()),
        }
    }

    /// The key of item `i`, if the items are in a table.
    fn key(&self, i: usize) -> Option<&'a str> {
        self.value
            .as_object()
            .and_then(|items| items.keys().nth(i))
            .map(String::as_str)
    }

    fn typst_item(&self, i: usize) -> Option<&Value> {
        match self.key(i) {
            Some(key) => self.typst.get(key),
            None => self.typst.get(i),
        }
    }

    fn path_of(&self, i: usize) -> Vec<String> {
        let mut path = self.path.clone();
        path.push(self.key(i).map_or_else(|| i.to_string(), str::to_owned));
        path
    }
}

/// Whether the item's `value` is the `wanted` one, or one of those wanted;
/// a list has to have it.
fn matches(value: &Value, wanted: &toml::Value) -> bool {
    if let toml::Value::Array(any) = wanted {
        return any.iter().any(|wanted| matches(value, wanted));
    }
    let wanted = crate::schema::json_from_toml(wanted);
    let text = wanted.to_string();
    let same = |value: &Value| match (value, &wanted) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        // The values of a CSV file are texts.
        (Value::String(cell), Value::Number(_) | Value::Bool(_)) => *cell == text,
        (value, wanted) => value == wanted,
    };
    match value {
        Value::Array(items) => items.iter().any(same),
        value => same(value),
    }
}

/// An item's value for a frontmatter field typeset reads itself.
fn known(kind: FrontmatterKind, value: Value) -> Result<Value, String> {
    let expected = match kind {
        FrontmatterKind::Text => match value {
            Value::String(_) => return Ok(value),
            _ => "a text",
        },
        FrontmatterKind::Date => {
            match value
                .as_str()
                .and_then(date_text)
                .filter(|date| date.contains('-'))
            {
                Some(date) => return Ok(date.into()),
                None => "a date like `2026-12-01`",
            }
        }
        FrontmatterKind::Bool => match &value {
            Value::Bool(_) => return Ok(value),
            Value::String(text) if text == "true" || text == "false" => {
                return Ok((text == "true").into());
            }
            _ => "`true` or `false`",
        },
        FrontmatterKind::Int => {
            let number = value
                .as_i64()
                .or_else(|| value.as_str().and_then(|text| text.trim().parse().ok()));
            match number {
                Some(number) => return Ok(number.into()),
                None => "a whole number",
            }
        }
        FrontmatterKind::TextList => match value {
            Value::String(_) => return Ok(Value::Array(vec![value])),
            Value::Array(ref items) if items.iter().all(Value::is_string) => return Ok(value),
            _ => "a text or a list of texts",
        },
        FrontmatterKind::Menu => {
            let places = crate::menus::places(&value)?;
            return serde_json::to_value(places).map_err(|err| err.to_string());
        }
    };
    Err(format!("expected {expected}, found `{value}`"))
}
