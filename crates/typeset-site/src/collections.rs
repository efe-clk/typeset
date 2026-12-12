//! Collections: folders with a `_collection.toml`.
//!
//! - A page belongs to the nearest enclosing collection folder, subfolders
//!   included. The folder's `index.typ` is not a member but the collection's
//!   list page; without one, typeset generates the list page.
//! - A collection exists once per language. `_collection.toml` in
//!   `content/news/` applies to every language; one in a language folder
//!   (`content/en/news/`) applies to that language only and wins.
//! - Pages are sorted by `sort_by` and `order`; ties are broken by title,
//!   then by path, so the order is always the same. Titles are in the
//!   alphabetical order of the collection's language ([`Collation`]).
//! - With `paginate = n`, the list is split into pages of `n`: the first at
//!   the list page's URL, the others at `<url>page/2/`, `<url>page/3/`, ...

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use typeset_typst::Collation;

use crate::config::Config;
use crate::content_schema::ContentSchema;
use crate::discover::{COLLECTION_FILE, Content, DiscoverError, MarkedDir, Source};
use crate::schema::{line_column, locate};
use crate::site::IndexEntry;

/// The template of a list page whose collection and page name none.
pub const DEFAULT_TEMPLATE: &str = "collection.html";

/// `_collection.toml`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CollectionConfig {
    /// The title of a generated list page.
    pub title: Option<String>,
    #[serde(default)]
    pub sort_by: SortBy,
    /// Default: newest first for dates, ascending otherwise.
    pub order: Option<Order>,
    /// Pages per list page; no pagination if missing.
    pub paginate: Option<usize>,
    /// The list page's template; default `collection.html`.
    pub template: Option<String>,
    /// Whether the collection gets a feed.
    #[serde(default)]
    pub feed: bool,
    /// The fields of its pages' frontmatter ([`crate::content_schema`]).
    pub schema: Option<toml::Table>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SortBy {
    #[default]
    Date,
    Weight,
    Title,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Order {
    Asc,
    Desc,
}

impl CollectionConfig {
    fn order(&self) -> Order {
        self.order.unwrap_or(match self.sort_by {
            SortBy::Date => Order::Desc,
            SortBy::Weight | SortBy::Title => Order::Asc,
        })
    }
}

/// A `_collection.toml` that was read.
#[derive(Debug, Clone)]
pub struct CollectionDef {
    pub dir: MarkedDir,
    pub config: CollectionConfig,
    /// `config.schema`, read.
    pub(crate) schema: Option<ContentSchema>,
}

/// Reads every `_collection.toml`. Reports every broken file.
pub fn load(root: &Path, content: &Content) -> Result<Vec<CollectionDef>, Vec<DiscoverError>> {
    let mut defs = Vec::new();
    let mut errors = Vec::new();
    for dir in &content.collections {
        let path = dir.path.join(COLLECTION_FILE);
        let located = |at: Option<(usize, usize)>, message: String| DiscoverError {
            path: path.clone(),
            at,
            message,
        };
        let error = |message: String| located(None, message);
        let text = match std::fs::read_to_string(root.join(&path)) {
            Ok(text) => text,
            Err(err) => {
                errors.push(error(format!("cannot read it: {err}")));
                continue;
            }
        };
        let what = format!("while reading `{}`", crate::site::slash_path(&path));
        let parsed = typeset_html::guard::catch(&what, || {
            let config = toml::from_str::<CollectionConfig>(&text).map_err(|err| {
                vec![located(
                    err.span().map(|span| line_column(&text, span.start)),
                    err.message().to_owned(),
                )]
            })?;
            if config.paginate == Some(0) {
                return Err(vec![error("`paginate` must be at least 1".into())]);
            }
            let schema = config
                .schema
                .as_ref()
                .map(ContentSchema::parse_frontmatter)
                .transpose()
                .map_err(|issues| {
                    issues
                        .into_iter()
                        .map(|mut issue| {
                            issue.path.insert(0, "schema".to_owned());
                            located(locate(&text, &issue.path), issue.to_string())
                        })
                        .collect::<Vec<_>>()
                })?;
            Ok(CollectionDef {
                dir: dir.clone(),
                config,
                schema,
            })
        });
        match parsed {
            Ok(Ok(def)) => defs.push(def),
            Ok(Err(more)) => errors.extend(more),
            Err(crash) => errors.push(error(format!("{crash}; {}", typeset_html::guard::REPORT))),
        }
    }
    if errors.is_empty() {
        Ok(defs)
    } else {
        Err(errors)
    }
}

/// The collection a page in the folder `dirs` of the language `lang` belongs
/// to: the nearest folder's. At the same folder, the language's own file
/// wins.
pub(crate) fn nearest<'a>(
    defs: &'a [CollectionDef],
    dirs: &[String],
    lang: &str,
) -> Option<&'a CollectionDef> {
    defs.iter()
        .filter(|def| def.dir.lang.as_deref().is_none_or(|own| own == lang))
        .filter(|def| dirs.starts_with(&def.dir.dirs))
        .max_by_key(|def| (def.dir.dirs.len(), def.dir.lang.is_some()))
}

/// The schema of the pages [`build`] puts into a collection with `source`.
pub(crate) fn schema_of<'a>(
    defs: &'a [CollectionDef],
    source: &Source,
) -> Option<(&'a CollectionDef, &'a ContentSchema)> {
    let def = nearest(defs, &source.dirs, &source.lang)?;
    let list_page = source.name.is_none() && source.dirs.len() == def.dir.dirs.len();
    if list_page || crate::route::is_not_found(source) {
        return None;
    }
    Some((def, def.schema.as_ref()?))
}

/// A collection in one language.
#[derive(Debug, Clone, PartialEq)]
pub struct Collection {
    /// The folder's URL segments joined with `/`: `news`, `blog/notes`.
    pub name: String,
    pub lang: String,
    /// The folder with the `_collection.toml` that applies.
    pub path: PathBuf,
    /// The URL of the (first) list page, relative to `base_url`.
    pub url: String,
    pub config: CollectionConfig,
    /// The folder's `index.typ` for this language, if any.
    pub list_page: Option<PathBuf>,
    /// The member pages, sorted, as positions in the site index.
    pub pages: Vec<usize>,
}

impl Collection {
    /// How many list pages there are (at least one).
    pub fn page_count(&self) -> usize {
        page_count(self.pages.len(), self.config.paginate)
    }

    /// The URL of list page `number` (1-based).
    pub fn page_url(&self, number: usize) -> String {
        page_url(&self.url, number)
    }

    /// The members on list page `number` (1-based).
    pub fn page_items(&self, number: usize) -> &[usize] {
        page_items(&self.pages, self.config.paginate, number)
    }
}

/// How many list pages `len` items need with `paginate` per page.
pub(crate) fn page_count(len: usize, paginate: Option<usize>) -> usize {
    match paginate {
        Some(size) => len.div_ceil(size).max(1),
        None => 1,
    }
}

/// The URL of list page `number` (1-based) of a list at `url`.
pub(crate) fn page_url(url: &str, number: usize) -> String {
    if number <= 1 {
        url.to_owned()
    } else {
        format!("{url}page/{number}/")
    }
}

/// The items on list page `number` (1-based).
pub(crate) fn page_items(items: &[usize], paginate: Option<usize>, number: usize) -> &[usize] {
    match paginate {
        Some(size) => {
            let start = ((number - 1) * size).min(items.len());
            let end = (start + size).min(items.len());
            &items[start..end]
        }
        None => items,
    }
}

/// Puts the pages of the index into collections. `sources` gives the source
/// of each index entry by its path.
pub fn build(
    defs: &[CollectionDef],
    entries: &[IndexEntry],
    sources: &HashMap<String, &Source>,
    config: &Config,
) -> Vec<Collection> {
    // The settings for each (name, language).
    let mut settings: BTreeMap<(String, String), &CollectionDef> = BTreeMap::new();
    for def in defs.iter().filter(|def| def.dir.lang.is_none()) {
        for lang in &config.languages {
            settings.insert((def.dir.dirs.join("/"), lang.clone()), def);
        }
    }
    for def in defs {
        if let Some(lang) = &def.dir.lang {
            settings.insert((def.dir.dirs.join("/"), lang.clone()), def);
        }
    }

    let mut members: BTreeMap<(String, String), Vec<usize>> = BTreeMap::new();
    let mut list_pages: HashMap<(String, String), PathBuf> = HashMap::new();
    for (i, entry) in entries.iter().enumerate() {
        let Some(source) = sources.get(&entry.path) else {
            continue;
        };
        if crate::route::is_not_found(source) {
            continue;
        }
        // The nearest enclosing collection folder.
        for depth in (0..=source.dirs.len()).rev() {
            let key = (source.dirs[..depth].join("/"), source.lang.clone());
            if !settings.contains_key(&key) {
                continue;
            }
            if depth == source.dirs.len() && source.name.is_none() {
                list_pages.insert(key, source.path.clone());
            } else {
                members.entry(key).or_default().push(i);
            }
            break;
        }
    }

    let mut collections = Vec::new();
    for (key, def) in settings {
        let pages = members.remove(&key).unwrap_or_default();
        let list_page = list_pages.remove(&key);
        let (name, lang) = key;
        // A language without pages or list page has no collection, except
        // the default language.
        if pages.is_empty() && list_page.is_none() && lang != config.default_lang {
            continue;
        }
        let mut collection = Collection {
            url: list_url(&def.dir.dirs, &lang, config),
            name,
            lang,
            path: def.dir.path.clone(),
            config: def.config.clone(),
            list_page,
            pages,
        };
        sort(&mut collection, entries);
        collections.push(collection);
    }
    collections
}

/// The URL of a collection folder in a language, like a page's.
fn list_url(dirs: &[String], lang: &str, config: &Config) -> String {
    let mut url = String::from("/");
    if lang != config.default_lang {
        url.push_str(lang);
        url.push('/');
    }
    for dir in dirs {
        url.push_str(dir);
        url.push('/');
    }
    url
}

fn sort(collection: &mut Collection, entries: &[IndexEntry]) {
    let order = collection.config.order();
    sort_pages(
        &mut collection.pages,
        entries,
        collection.config.sort_by,
        order,
        &collection.lang,
    );
}

/// Sorts positions in the site index; ties by title (in the order of
/// `lang`), then path.
pub(crate) fn sort_pages(
    pages: &mut [usize],
    entries: &[IndexEntry],
    sort_by: SortBy,
    order: Order,
    lang: &str,
) {
    let descending = order == Order::Desc;
    let collation = Collation::new(lang);
    let titles: HashMap<usize, String> = pages
        .iter()
        .filter_map(|&i| Some((i, collation.key(entries[i].title.as_ref()?))))
        .collect();
    let title = |i: usize| titles.get(&i);
    pages.sort_by(|&a, &b| {
        let (x, y) = (&entries[a], &entries[b]);
        let primary = match sort_by {
            SortBy::Date => missing_last(x.date.as_ref(), y.date.as_ref(), descending),
            SortBy::Weight => directed(x.weight.cmp(&y.weight), descending),
            SortBy::Title => missing_last(title(a), title(b), descending),
        };
        primary
            .then_with(|| missing_last(title(a), title(b), false))
            .then_with(|| x.path.cmp(&y.path))
    });
}

fn directed(ordering: Ordering, descending: bool) -> Ordering {
    if descending {
        ordering.reverse()
    } else {
        ordering
    }
}

/// Compares optional values; missing ones come last in either order.
fn missing_last<T: Ord>(a: Option<&T>, b: Option<&T>, descending: bool) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => directed(a.cmp(b), descending),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}
