//! Rendering every output page with its template.
//!
//! Output pages are the compiled pages, the list pages of collections (from
//! `index.typ` or generated, once per page of a paginated list), the term
//! lists of taxonomies and the pages of terms.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

use minijinja::Value;
use minijinja::value::Serde;
use rayon::prelude::*;
use serde_json::{Value as Json, json};
use typeset_typst::{Collation, Diagnostic};

use crate::collections::{self, Collection};
use crate::config::Config;
use crate::data_files::{DataFiles, TemplateData, Used};
use crate::feeds::{self, FeedSource};
use crate::menus::{self, Menus};
use crate::queries::Pages;
use crate::relations::Relations;
use crate::reuse::Renders;
use crate::seo::{self, LinkedData, PageSeo};
use crate::site::{self, Compilation, CompiledPage, SiteAsset, slash_path};
use crate::taxonomies::{Taxonomy, Term};
use crate::templates::{self, ASSETS_VAR, INTEGRITY_VAR, PRELOAD_VAR, Templates};
use crate::translations::Translation;
use crate::{aliases, data, route};

/// The template of a taxonomy's list of terms.
pub const TAXONOMY_TEMPLATE: &str = "taxonomy.html";

/// The template of a term's page.
pub const TERM_TEMPLATE: &str = "term.html";

/// The template of the built-in 404 page.
pub const NOT_FOUND_TEMPLATE: &str = "404.html";

/// A page as a complete HTML document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedPage {
    /// Where the page comes from: the source file relative to the site root,
    /// the folder of a collection for a generated list page, or
    /// ``taxonomy `tags` `` for taxonomy and term pages.
    pub path: PathBuf,
    /// The URL, relative to `base_url`.
    pub url: String,
    pub html: Arc<str>,
    /// Whether the page belongs in the sitemap: not `noindex`, and its
    /// canonical URL is its own.
    pub sitemap: bool,
    /// When the page last changed (`updated`, else `date`), ISO 8601.
    pub lastmod: Option<String>,
    /// The page in every language, itself included, for `hreflang`:
    /// (language or `x-default`, full URL). Empty if it has no indexable
    /// translation.
    pub alternates: Vec<(String, String)>,
    /// Whether the page belongs in the search index: a compiled page in
    /// the sitemap, not a 404 page.
    pub search: bool,
    /// Whether the page has MathML and loads typeset's math files
    /// ([`crate::math`]).
    pub math: bool,
}

/// The result of rendering the compiled site.
#[derive(Debug)]
pub struct Rendering {
    /// The pages that rendered: compiled pages first (in path order), then
    /// generated ones.
    pub pages: Vec<RenderedPage>,
    /// Generated files: feeds ([`crate::feeds`]), the sitemap and
    /// `robots.txt` ([`crate::sitemap`]).
    pub files: Vec<GeneratedFile>,
    /// Generated binary files: the search index ([`crate::search`]) and
    /// the math files ([`crate::math`]).
    pub assets: Vec<SiteAsset>,
    /// How long building the search index took.
    pub search_time: std::time::Duration,
    /// The search index still to be made, with
    /// [`crate::site::SearchIndex::Later`].
    pub pending_search: Option<crate::search::PendingSearch>,
    pub errors: Vec<Diagnostic>,
    /// Wrong props of islands, where type errors are warnings.
    pub warnings: Vec<Diagnostic>,
}

/// A generated file that is not a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedFile {
    /// The URL, relative to `base_url`: `/news/atom.xml`.
    pub url: String,
    pub data: String,
    /// Where it comes from, for error messages.
    pub origin: String,
}

/// What an output page shows.
enum Kind<'a> {
    Page(&'a CompiledPage),
    /// A collection's list page, from its `index.typ` if it has one.
    Collection(Option<&'a CompiledPage>, &'a Collection),
    Taxonomy(&'a Taxonomy),
    Term(&'a Taxonomy, &'a Term),
    /// The built-in 404 page of a language, when the site has none.
    NotFound(&'a str),
}

struct Job<'a> {
    kind: Kind<'a>,
    /// The page of a paginated list, 1-based.
    number: usize,
}

/// The context keys whose values [`Shared`] holds: hashed once per build
/// for [`Renders`], not per page.
const SHARED_KEYS: [&str; 9] = [
    "site",
    // Part of `site`.
    "theme",
    "pages",
    "collections",
    "sections",
    "taxonomies",
    ASSETS_VAR,
    PRELOAD_VAR,
    INTEGRITY_VAR,
];

/// The context keys of lists, in [`Shared::lists`]: hashed once per list.
const LIST_KEYS: [&str; 3] = ["collection", "taxonomy", "term"];

/// A value for templates with a hash of it.
struct Hashed {
    value: Value,
    hash: blake3::Hash,
}

impl Hashed {
    /// The object `fields` (a JSON object), with `pages` (index
    /// positions) as its `pages` if given.
    fn new(
        fields: &Json,
        pages: Option<&[usize]>,
        list_of: &dyn Fn(&[usize]) -> Value,
        hashes: &[blake3::Hash],
    ) -> Self {
        let mut hasher = blake3::Hasher::new();
        // Writing JSON to a hasher cannot fail.
        let _ = serde_json::to_writer(&mut hasher, fields);
        let mut map: BTreeMap<String, Value> = BTreeMap::new();
        if let Json::Object(object) = fields {
            for (key, value) in object {
                map.insert(key.clone(), Value::from(Serde(value)));
            }
        }
        if let Some(pages) = pages {
            hasher.update(b"pages");
            for &i in pages {
                hasher.update(hashes[i].as_bytes());
            }
            map.insert("pages".into(), list_of(pages));
        }
        Self {
            value: Value::from(map),
            hash: hasher.finalize(),
        }
    }
}

/// Values shared by all pages.
struct Shared {
    /// `collection`, `taxonomy` and `term` of each list, by that key and
    /// the URL of its first page (`term/tags/rust/`).
    lists: HashMap<String, Hashed>,
    /// `site` per language; its `menus` are filled in for each page.
    site: HashMap<String, BTreeMap<String, Value>>,
    /// The menus of each language.
    menus: Menus,
    pages: Value,
    /// The JSON of each index entry, as templates see it.
    entries: Vec<Json>,
    /// The same as template values.
    values: Vec<Value>,
    /// A hash of the entries and of which collection has which: what
    /// `pages`, `collections` and `sections` are made from.
    entries_hash: blake3::Hash,
    /// `collections`, `sections` and `taxonomies` per language.
    collections: HashMap<String, Value>,
    sections: HashMap<String, Value>,
    taxonomies: HashMap<String, Value>,
    /// Logical asset path → URL, for `asset()`.
    assets: Value,
    /// Logical script path → URLs of the parts it imports, for `script()`.
    preload: Value,
    /// Script URL → `integrity` value, for `script()`.
    integrity: Value,
    /// `feeds`: per language the collections' feeds, per term URL the
    /// term's.
    collection_feeds: HashMap<String, Vec<Json>>,
    term_feeds: HashMap<String, Vec<Json>>,
    /// The name of each page with a title, generated ones included, by URL
    /// (relative to `base_url`), for breadcrumbs.
    names: HashMap<String, String>,
    /// The home page of each language (relative to `base_url`): `/en/` if
    /// there is one, else the site's `/`.
    homes: HashMap<String, String>,
    /// The translations of each index entry.
    translations: Vec<Vec<Translation>>,
    /// The translations of generated pages, by URL (of the first page of
    /// a list).
    generated_translations: HashMap<String, Vec<Translation>>,
}

/// The collections of one language as a tree, for `sections`: a menu of the
/// whole site.
struct Sections<'a> {
    all: &'a [&'a Collection],
    /// The title and the weight of pages by URL.
    names: &'a HashMap<String, String>,
    weights: &'a HashMap<&'a str, i64>,
    base: &'a str,
    list_of: &'a dyn Fn(&[usize]) -> Value,
    collation: Collation,
}

impl Sections<'_> {
    /// The collections right below `parent` (by name), by the weight of
    /// their list page, then by title, in the alphabetical order of the
    /// language.
    fn below(&self, parent: Option<&str>) -> Value {
        let title = |c: &Collection| self.names.get(&c.url).unwrap_or(&c.name).clone();
        let mut found: Vec<&Collection> = self
            .all
            .iter()
            .copied()
            .filter(|c| self.parent(c) == parent)
            .collect();
        found.sort_by_cached_key(|c| {
            let weight = self.weights.get(c.url.as_str()).copied().unwrap_or(0);
            (weight, self.collation.key(&title(c)), c.name.clone())
        });
        found
            .into_iter()
            .map(|c| {
                Value::from(BTreeMap::from([
                    ("name", Value::from(c.name.clone())),
                    ("title", Value::from(title(c))),
                    ("url", Value::from(format!("{}{}", self.base, c.url))),
                    ("pages", (self.list_of)(&c.pages)),
                    ("sections", self.below(Some(&c.name))),
                ]))
            })
            .collect()
    }

    /// The name of the nearest collection around `c`.
    fn parent(&self, c: &Collection) -> Option<&str> {
        self.all
            .iter()
            .map(|other| other.name.as_str())
            .filter(|name| {
                *name != c.name
                    && (name.is_empty()
                        || c.name
                            .strip_prefix(name)
                            .is_some_and(|rest| rest.starts_with('/')))
            })
            .max_by_key(|name| name.len())
    }
}

/// What pages are rendered with, besides their own contents.
pub(crate) struct Sources<'a> {
    pub theme: Option<&'a crate::theme::Theme>,
    pub templates: &'a Templates,
    pub data_files: &'a Arc<DataFiles>,
}

/// Renders every output page and makes the feeds and the redirects of
/// aliases. `now` is the build time (`YYYY-MM-DDTHH:MM:SS`, UTC);
/// `in_static`: whether `static/` has a file for a URL.
pub(crate) fn render(
    config: &Config,
    sources: &Sources<'_>,
    compilation: &Compilation,
    now: &str,
    in_static: &(dyn Fn(&str) -> bool + Sync),
    renders: Option<&Renders<'_>>,
) -> Rendering {
    let &Sources {
        theme,
        templates,
        data_files,
    } = sources;
    let entries: Vec<Json> = compilation
        .index
        .pages
        .par_iter()
        .map(|entry| data::entry(entry, config, data::base_path(config)))
        .collect();
    // Each entry becomes a template value once; lists share them.
    let values: Vec<Value> = entries.par_iter().map(|e| Value::from(Serde(e))).collect();
    let hashes: Vec<blake3::Hash> = entries
        .par_iter()
        .map(|entry| {
            let mut hasher = blake3::Hasher::new();
            // Writing JSON to a hasher cannot fail.
            let _ = serde_json::to_writer(&mut hasher, entry);
            hasher.finalize()
        })
        .collect();
    let list_of = |indices: &[usize]| -> Value {
        Value::from(
            indices
                .iter()
                .map(|&i| values[i].clone())
                .collect::<Vec<Value>>(),
        )
    };
    let mut collections = HashMap::new();
    let mut taxonomies = HashMap::new();
    for lang in &config.languages {
        let map: BTreeMap<&str, Value> = compilation
            .collections
            .iter()
            .filter(|c| &c.lang == lang)
            .map(|c| (c.name.as_str(), list_of(&c.pages)))
            .collect();
        collections.insert(lang.clone(), Value::from(map));
        let map: BTreeMap<&str, Json> = compilation
            .taxonomies
            .iter()
            .filter(|t| &t.lang == lang)
            .map(|t| (t.name.as_str(), taxonomy_json(t, config)))
            .collect();
        taxonomies.insert(lang.clone(), Value::from(Serde(map)));
    }
    let feed_sources = feeds::sources(config, compilation);
    let mut collection_feeds: HashMap<String, Vec<Json>> = HashMap::new();
    let mut term_feeds: HashMap<String, Vec<Json>> = HashMap::new();
    for source in &feed_sources {
        let links = feed_links(source, config);
        if source.term {
            term_feeds.insert(source.url.clone(), links);
        } else {
            collection_feeds
                .entry(source.lang.clone())
                .or_default()
                .extend(links);
        }
    }
    let mut names: HashMap<String, String> = HashMap::new();
    for entry in &compilation.index.pages {
        if let Some(title) = &entry.title {
            names.insert(entry.url.clone(), title.clone());
        }
    }
    for collection in &compilation.collections {
        let name = collection
            .config
            .title
            .clone()
            .unwrap_or_else(|| collection.name.clone());
        names.entry(collection.url.clone()).or_insert(name);
    }
    for taxonomy in &compilation.taxonomies {
        names.insert(taxonomy.url.clone(), taxonomy.title().to_owned());
        for term in &taxonomy.terms {
            names.insert(term.url.clone(), term.name.clone());
        }
    }
    let base = data::base_path(config);
    let sections = config
        .languages
        .iter()
        .map(|lang| {
            let all: Vec<&Collection> = compilation
                .collections
                .iter()
                .filter(|c| &c.lang == lang)
                .collect();
            let tree = Sections {
                all: &all,
                names: &names,
                weights: &compilation
                    .index
                    .pages
                    .iter()
                    .map(|entry| (entry.url.as_str(), entry.weight))
                    .collect(),
                base,
                list_of: &list_of,
                collation: Collation::new(lang),
            };
            (lang.clone(), tree.below(None))
        })
        .collect();
    let list =
        |fields: Json, pages: Option<&[usize]>| Hashed::new(&fields, pages, &list_of, &hashes);
    let mut lists = HashMap::new();
    for c in &compilation.collections {
        let fields = json!({
            "name": c.name,
            "lang": c.lang,
            "url": format!("{base}{}", c.url),
            "title": c.config.title,
        });
        lists.insert(format!("collection{}", c.url), list(fields, Some(&c.pages)));
    }
    for t in &compilation.taxonomies {
        lists.insert(
            format!("taxonomy{}", t.url),
            list(taxonomy_json(t, config), None),
        );
        for term in &t.terms {
            let fields = json!({
                "name": term.name,
                "slug": term.slug,
                "url": format!("{base}{}", term.url),
                "taxonomy": t.name,
            });
            lists.insert(format!("term{}", term.url), list(fields, Some(&term.pages)));
        }
    }
    let shared = Shared {
        lists,
        names,
        generated_translations: generated_translations(compilation, config),
        homes: config
            .languages
            .iter()
            .map(|lang| {
                let own = format!("/{lang}/");
                let exists = compilation.pages.iter().any(|page| page.url == own)
                    || compilation.collections.iter().any(|c| c.url == own);
                let home = if lang != &config.default_lang && exists {
                    own
                } else {
                    "/".to_owned()
                };
                (lang.clone(), home)
            })
            .collect(),
        translations: compilation
            .index
            .pages
            .iter()
            .map(|entry| entry.translations.clone())
            .collect(),
        site: config
            .languages
            .iter()
            .map(|lang| {
                let Json::Object(fields) = data::site_value(config, theme, lang) else {
                    unreachable!("`site` is an object");
                };
                let fields = fields
                    .into_iter()
                    .map(|(key, value)| (key, Value::from(Serde(value))))
                    .collect();
                (lang.clone(), fields)
            })
            .collect(),
        menus: compilation.menus.clone(),
        pages: Value::from_object(Pages::new(
            values.clone(),
            &compilation.collections,
            &compilation.taxonomies,
            config,
        )),
        entries_hash: {
            let mut hasher = blake3::Hasher::new();
            for hash in &hashes {
                hasher.update(hash.as_bytes());
            }
            for c in &compilation.collections {
                let title = &c.config.title;
                hasher.update(
                    format!("{}\0{}\0{title:?}\0{:?}\0", c.name, c.lang, c.pages).as_bytes(),
                );
            }
            hasher.finalize()
        },
        entries,
        values: values.clone(),
        collections,
        sections,
        taxonomies,
        assets: Value::from(
            compilation
                .processed_assets
                .files
                .iter()
                .map(|(logical, file)| {
                    (
                        logical.clone(),
                        format!("{}/{}", data::base_path(config), file.path),
                    )
                })
                .collect::<BTreeMap<String, String>>(),
        ),
        preload: Value::from(
            compilation
                .processed_assets
                .preload
                .iter()
                .map(|(logical, parts)| {
                    (
                        logical.clone(),
                        parts
                            .iter()
                            .map(|path| format!("{}/{path}", data::base_path(config)))
                            .collect::<Vec<String>>(),
                    )
                })
                .collect::<BTreeMap<String, Vec<String>>>(),
        ),
        integrity: Value::from(
            compilation
                .processed_assets
                .integrity
                .iter()
                .map(|(path, value)| (format!("{}/{path}", data::base_path(config)), value.clone()))
                .collect::<BTreeMap<String, String>>(),
        ),
        collection_feeds,
        term_feeds,
    };

    let mut jobs = Vec::new();
    for page in &compilation.pages {
        let collection = compilation
            .collections
            .iter()
            .find(|c| c.list_page.as_ref() == Some(&page.source.path));
        match collection {
            Some(c) => jobs.extend((1..=c.page_count()).map(|number| Job {
                kind: Kind::Collection(Some(page), c),
                number,
            })),
            None => jobs.push(Job {
                kind: Kind::Page(page),
                number: 1,
            }),
        }
    }
    for c in compilation
        .collections
        .iter()
        .filter(|c| c.list_page.is_none())
    {
        jobs.extend((1..=c.page_count()).map(|number| Job {
            kind: Kind::Collection(None, c),
            number,
        }));
    }
    for taxonomy in &compilation.taxonomies {
        jobs.push(Job {
            kind: Kind::Taxonomy(taxonomy),
            number: 1,
        });
        for term in &taxonomy.terms {
            jobs.extend((1..=term.page_count(taxonomy)).map(|number| Job {
                kind: Kind::Term(taxonomy, term),
                number,
            }));
        }
    }
    if config.build.not_found {
        for lang in &config.languages {
            let url = not_found_url(lang, config);
            if !in_static(&url) && !compilation.pages.iter().any(|page| page.url == url) {
                jobs.push(Job {
                    kind: Kind::NotFound(lang),
                    number: 1,
                });
            }
        }
    }

    let positions: HashMap<&str, usize> = compilation
        .index
        .pages
        .iter()
        .enumerate()
        .map(|(i, entry)| (entry.path.as_str(), i))
        .collect();
    let reuse = renders.map(|renders| Reusing {
        renders,
        inputs: shared_inputs(&shared, config, templates),
    });
    let results: Vec<Result<RenderedPage, String>> = jobs
        .par_iter()
        .map(|job| {
            render_job(
                job,
                compilation,
                &shared,
                &positions,
                config,
                templates,
                data_files,
                reuse.as_ref(),
            )
        })
        .collect();
    let mut pages = Vec::new();
    let mut errors = Vec::new();
    for result in results {
        match result {
            Ok(page) => pages.push(page),
            Err(message) => errors.push(Diagnostic::error(message)),
        }
    }
    let mut files = feeds::generate(config, compilation, &feed_sources, now);
    files.extend(aliases::generate(config, compilation));
    Rendering {
        warnings: Vec::new(),
        pages,
        files,
        assets: Vec::new(),
        search_time: std::time::Duration::ZERO,
        pending_search: None,
        errors,
    }
}

/// A source's feeds as templates see them: `title`, `type` (media type),
/// `format` (`atom`, `rss`, `json`) and `url`.
fn feed_links(source: &FeedSource, config: &Config) -> Vec<Json> {
    let base = data::base_path(config);
    config
        .feeds
        .formats
        .iter()
        .map(|&format| {
            json!({
                "title": source.title,
                "type": format.media_type(),
                "format": format,
                "url": format!("{base}{}", source.feed_url(format)),
            })
        })
        .collect()
}

/// Rendered pages to use again, and what every page's inputs start with.
struct Reusing<'a> {
    renders: &'a Renders<'a>,
    inputs: blake3::Hash,
}

/// A hash of what every page's template gets besides its own context: the
/// settings, the templates and their words, and the shared values.
fn shared_inputs(shared: &Shared, config: &Config, templates: &Templates) -> blake3::Hash {
    let mut hasher = blake3::Hasher::new();
    hasher.update(format!("{config:?}").as_bytes());
    hasher.update(templates.fingerprint().as_bytes());
    hasher.update(shared.entries_hash.as_bytes());
    let values = [
        serde_json::to_vec(&by_lang(&shared.site)),
        serde_json::to_vec(&shared.menus),
        serde_json::to_vec(&by_lang(&shared.taxonomies)),
        serde_json::to_vec(&shared.assets),
        serde_json::to_vec(&shared.preload),
        serde_json::to_vec(&shared.integrity),
    ];
    for value in values {
        // A value that cannot be written out: nothing is reused.
        let Ok(bytes) = value else {
            return blake3::hash(b"never the same");
        };
        hasher.update(&(bytes.len() as u64).to_le_bytes());
        hasher.update(&bytes);
    }
    hasher.finalize()
}

/// The values of `map` by language, sorted.
fn by_lang<T>(map: &HashMap<String, T>) -> Vec<(&String, &T)> {
    let mut sorted: Vec<(&String, &T)> = map.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(b.0));
    sorted
}

/// A hash of everything the template `name` gets for one page, or `None`
/// if it cannot be written out.
fn page_inputs(
    shared: blake3::Hash,
    name: &str,
    context: &BTreeMap<&str, Value>,
    lists: &[&Hashed],
    relations: blake3::Hash,
) -> Option<blake3::Hash> {
    let mut hasher = blake3::Hasher::new();
    hasher.update(shared.as_bytes());
    hasher.update(name.as_bytes());
    hasher.update(relations.as_bytes());
    for list in lists {
        hasher.update(list.hash.as_bytes());
    }
    for (key, value) in context {
        if SHARED_KEYS.contains(key) || LIST_KEYS.contains(key) {
            continue;
        }
        hasher.update(b"\0");
        hasher.update(key.as_bytes());
        hasher.update(b"\0");
        serde_json::to_writer(&mut hasher, value).ok()?;
    }
    Some(hasher.finalize())
}

/// Adds the pages that belong with a page to its `page`: the same as
/// [`data::page`] gives Typst. `values`: the pages of the index.
fn add_relations(
    fields: &mut BTreeMap<String, Value>,
    relations: Option<&Relations>,
    values: &[Value],
    config: &Config,
) {
    let one = |i: Option<usize>| i.map_or(Value::from(()), |i| values[i].clone());
    let all = |pages: &[usize]| -> Value { pages.iter().map(|&i| values[i].clone()).collect() };
    let none = Relations::default();
    let relations = relations.unwrap_or(&none);
    let series = relations.series.as_ref().map(|series| {
        let mut map: BTreeMap<String, Value> = BTreeMap::new();
        if let Json::Object(own) = data::series_fields(series, data::base_path(config)) {
            map.extend(own.iter().map(|(k, v)| (k.clone(), Value::from(Serde(v)))));
        }
        map.insert("pages".into(), all(&series.pages));
        map.insert("previous".into(), one(series.previous()));
        map.insert("next".into(), one(series.next()));
        map
    });
    fields.extend([
        ("related".into(), all(&relations.related)),
        ("series".into(), series.map_or(Value::from(()), Value::from)),
        ("previous".into(), one(relations.previous)),
        ("next".into(), one(relations.next)),
        ("backlinks".into(), all(&relations.backlinks)),
    ]);
}

#[expect(clippy::too_many_arguments)]
fn render_job(
    job: &Job<'_>,
    compilation: &Compilation,
    shared: &Shared,
    positions: &HashMap<&str, usize>,
    config: &Config,
    templates: &Templates,
    data_files: &Arc<DataFiles>,
    reuse: Option<&Reusing<'_>>,
) -> Result<RenderedPage, String> {
    let base = data::base_path(config);
    let href = |url: &str| format!("{base}{url}");
    let items =
        |indices: &[usize]| -> Vec<&Json> { indices.iter().map(|&i| &shared.entries[i]).collect() };

    // The compiled page shown, if any.
    let source = match job.kind {
        Kind::Page(page) | Kind::Collection(Some(page), _) => Some(page),
        _ => None,
    };
    let taxonomy_path = |t: &Taxonomy| PathBuf::from(format!("taxonomy `{}`", t.name));
    let (path, lang, url, default_template, title) = match job.kind {
        Kind::Page(page) => (
            page.source.path.clone(),
            page.source.lang.clone(),
            page.url.clone(),
            templates::DEFAULT_TEMPLATE,
            None,
        ),
        Kind::Collection(page, c) => (
            page.map_or_else(|| c.path.clone(), |page| page.source.path.clone()),
            c.lang.clone(),
            c.page_url(job.number),
            c.config
                .template
                .as_deref()
                .unwrap_or(collections::DEFAULT_TEMPLATE),
            c.config.title.clone(),
        ),
        Kind::Taxonomy(t) => (
            taxonomy_path(t),
            t.lang.clone(),
            t.url.clone(),
            TAXONOMY_TEMPLATE,
            Some(t.title().to_owned()),
        ),
        Kind::Term(t, term) => (
            taxonomy_path(t),
            t.lang.clone(),
            term.page_url(job.number),
            TERM_TEMPLATE,
            Some(term.name.clone()),
        ),
        Kind::NotFound(lang) => (
            PathBuf::from(format!("built-in {}", route::NOT_FOUND)),
            lang.to_owned(),
            not_found_url(lang, config),
            NOT_FOUND_TEMPLATE,
            Some(
                templates
                    .i18n()
                    .text(lang, "not_found.title")
                    .map_err(|message| format!("built-in {}: {message}", route::NOT_FOUND))?
                    .to_owned(),
            ),
        ),
    };
    // The page servers show for unknown addresses: never indexed.
    let not_found = url.ends_with(route::NOT_FOUND);
    let name = source
        .and_then(|page| page.meta.template.as_deref())
        .unwrap_or(default_template);

    // `page`: the index entry, or for a generated page what is known.
    let mut fields: BTreeMap<String, Value> = BTreeMap::new();
    match source {
        Some(page) => {
            let i = positions[slash_path(&page.source.path).as_str()];
            if let Json::Object(map) = &shared.entries[i] {
                for (key, value) in map {
                    fields.insert(key.clone(), Value::from(Serde(value)));
                }
            }
            fields.insert("word_count".into(), Value::from(page.words));
        }
        None => {
            let generated = json!({
                "path": format!("/{}", slash_path(&path)),
                "lang": lang,
                "title": title,
                "date": null,
                "updated": null,
                "summary": null,
                "draft": false,
                "noindex": false,
                "weight": 0,
                "reading_time": 0,
                "word_count": 0,
                "translation_key": null,
                "authors": config.author.iter().collect::<Vec<_>>(),
                "terms": {},
                "term_links": {},
                "frontmatter": {},
            });
            if let Json::Object(map) = generated {
                for (key, value) in map {
                    fields.insert(key, Value::from(Serde(value)));
                }
            }
        }
    }
    fields.insert("url".into(), Value::from(href(&url)));
    let permalink = config
        .base_url
        .join(url.trim_start_matches('/'))
        .map(String::from)
        .unwrap_or_default();
    // A `canonical` was checked when the page was compiled.
    let canonical = source
        .and_then(|page| page.meta.canonical.as_deref())
        .and_then(|canonical| site::canonical_url(canonical, config).ok())
        .unwrap_or_else(|| permalink.clone());
    let noindex = not_found || source.is_some_and(|page| page.meta.noindex);
    fields.insert("noindex".into(), Value::from(noindex));
    let sitemap = !noindex && canonical == permalink;

    // Translations: a compiled page's own; a list's also those of the
    // lists of other languages.
    let mut translations: Vec<Translation> = source
        .map(|page| {
            let i = positions[slash_path(&page.source.path).as_str()];
            shared.translations[i].clone()
        })
        .unwrap_or_default();
    let first_url = match job.kind {
        Kind::Collection(_, c) => Some(&c.url),
        Kind::Taxonomy(t) => Some(&t.url),
        Kind::Term(_, term) => Some(&term.url),
        Kind::Page(_) | Kind::NotFound(_) => None,
    };
    if let Some(found) = first_url.and_then(|url| shared.generated_translations.get(url)) {
        for t in found {
            if translations.iter().all(|known| known.lang != t.lang) {
                translations.push(t.clone());
            }
        }
        translations.sort_by_key(|t| config.languages.iter().position(|l| *l == t.lang));
    }
    // Only the first page of a list has the others' first pages as its
    // equivalents.
    let alternates = if sitemap && job.number == 1 {
        alternates(&lang, &permalink, &translations, config)
    } else {
        Vec::new()
    };
    fields.insert(
        "translations".into(),
        Value::from(Serde(
            translations
                .iter()
                .map(|t| json!({ "lang": t.lang, "url": href(&t.url), "title": t.title }))
                .collect::<Vec<_>>(),
        )),
    );
    fields.insert(
        "alternates".into(),
        Value::from(Serde(
            alternates
                .iter()
                .map(|(lang, url)| json!({ "lang": lang, "url": url }))
                .collect::<Vec<_>>(),
        )),
    );
    let lastmod = source.and_then(|page| page.meta.updated.clone().or(page.meta.date.clone()));
    fields.insert("permalink".into(), Value::from(permalink));
    fields.insert("canonical".into(), Value::from(canonical.clone()));
    let content = source
        .map(|page| typeset_html::serialize(&page.page.body))
        .unwrap_or_default();
    // `page.pdf`: the URL of the page's PDF version, if it has one.
    fields.insert(
        "pdf".into(),
        Value::from(source.and_then(|page| page.pdf.as_deref()).map(href)),
    );
    // `page.math`: the math stylesheet and font, if the page has MathML.
    let math = crate::math::has_math(&content);
    fields.insert(
        "math".into(),
        Value::from(Serde(math.then(|| {
            let files = &*crate::math::FILES;
            json!({ "css": href(&files.css_url), "font": href(&files.font_url) })
        }))),
    );
    fields.insert("content".into(), Value::from_safe_string(content));
    let toc = source.map(|page| page.toc.as_slice()).unwrap_or_default();
    fields.insert("toc".into(), Value::from(Serde(toc)));
    let default_authors: Vec<String> = config.author.iter().cloned().collect();
    let default_image = seo::default_image(config);
    let page_seo = match source {
        Some(page) => PageSeo {
            title: page.meta.title.as_deref().or(title.as_deref()),
            description: page.meta.summary.as_deref(),
            lang: &lang,
            image: page.image.as_deref(),
            date: page.meta.date.as_deref(),
            updated: page.meta.updated.as_deref(),
            authors: if page.meta.authors.is_empty() {
                &default_authors
            } else {
                &page.meta.authors
            },
            tags: page
                .meta
                .terms
                .values()
                .flatten()
                .map(String::as_str)
                .collect(),
        },
        None => PageSeo {
            title: title.as_deref(),
            description: None,
            lang: &lang,
            image: default_image.as_deref(),
            date: None,
            updated: None,
            authors: &default_authors,
            tags: Vec::new(),
        },
    };
    fields.insert(
        "seo".into(),
        Value::from(Serde(seo::page_json(&page_seo, config))),
    );
    let home_url = if lang == config.default_lang {
        "/".to_owned()
    } else {
        format!("/{lang}/")
    };
    let linked = LinkedData {
        canonical: &canonical,
        home: url == home_url,
        ancestors: ancestors(&url, &lang, &home_url, &shared.names, config),
    };
    let json_ld = if not_found {
        String::new()
    } else {
        seo::json_ld(&page_seo, &linked, config)
    };
    fields.insert("json_ld".into(), Value::from_safe_string(json_ld));

    let mut feeds = shared
        .collection_feeds
        .get(&lang)
        .cloned()
        .unwrap_or_default();
    if let Kind::Term(_, term) = job.kind {
        feeds.extend(
            shared
                .term_feeds
                .get(&term.url)
                .into_iter()
                .flatten()
                .cloned(),
        );
    }

    let mut site = shared.site.get(&lang).cloned().unwrap_or_default();
    site.insert(
        "menus".into(),
        menus::for_page(&shared.menus, &lang, &url, config),
    );
    let theme = site.get("theme").cloned().unwrap_or_default();
    let mut context = BTreeMap::from([
        ("site", Value::from(site)),
        ("theme", theme),
        // `page` comes last: its relations are known by their hash.
        ("pages", shared.pages.clone()),
        (
            "collections",
            shared.collections.get(&lang).cloned().unwrap_or_default(),
        ),
        (
            "sections",
            shared.sections.get(&lang).cloned().unwrap_or_default(),
        ),
        (
            "taxonomies",
            shared.taxonomies.get(&lang).cloned().unwrap_or_default(),
        ),
        ("feeds", Value::from(Serde(feeds))),
        ("home", Value::from(href(&shared.homes[&lang]))),
        (
            "search",
            Value::from(
                config
                    .build
                    .search
                    .then(|| href(&format!("/{}/", crate::search::BUNDLE_DIR))),
            ),
        ),
        ("lang", Value::from(lang)),
        (ASSETS_VAR, shared.assets.clone()),
        (PRELOAD_VAR, shared.preload.clone()),
        (INTEGRITY_VAR, shared.integrity.clone()),
    ]);

    // A paginated list: (URL of its first page, all items, per page).
    let mut list: Option<(&str, &[usize], Option<usize>)> = None;
    // Lists: made once per build, shared by their pages ([`Shared::lists`]).
    let mut lists: Vec<&Hashed> = Vec::new();
    let mut add_list = |key: &'static str, url: &str, context: &mut BTreeMap<&str, Value>| {
        let list = &shared.lists[&format!("{key}{url}")];
        context.insert(key, list.value.clone());
        lists.push(list);
    };
    match job.kind {
        Kind::Collection(_, c) => {
            add_list("collection", &c.url, &mut context);
            list = Some((&c.url, &c.pages, c.config.paginate));
        }
        Kind::Taxonomy(t) => add_list("taxonomy", &t.url, &mut context),
        Kind::Term(t, term) => {
            add_list("taxonomy", &t.url, &mut context);
            add_list("term", &term.url, &mut context);
            list = Some((&term.url, &term.pages, t.config.paginate));
        }
        Kind::Page(_) | Kind::NotFound(_) => {}
    }
    if let Some((first, all, paginate)) = list {
        let total = collections::page_count(all.len(), paginate);
        let page_url = |number: usize| href(&collections::page_url(first, number));
        context.insert(
            "paginator",
            Value::from(Serde(json!({
                "number": job.number,
                "total": total,
                "pages": items(collections::page_items(all, paginate, job.number)),
                "urls": (1..=total).map(page_url).collect::<Vec<_>>(),
                "previous": (job.number > 1).then(|| page_url(job.number - 1)),
                "next": (job.number < total).then(|| page_url(job.number + 1)),
            }))),
        );
    }

    // The pages that belong with it are shared values, hashed with all
    // entries: which ones they are is enough here.
    let relations = source
        .map(|page| &compilation.relations[positions[slash_path(&page.source.path).as_str()]]);
    let inputs = reuse.and_then(|reuse| {
        context.insert("page", Value::from(fields.clone()));
        let related = blake3::hash(format!("{relations:?}").as_bytes());
        page_inputs(reuse.inputs, name, &context, &lists, related)
    });
    let kept = reuse
        .zip(inputs.as_ref())
        .and_then(|(reuse, inputs)| reuse.renders.get(&url, inputs, data_files));
    let html = match kept {
        Some(html) => html,
        None => {
            let shown = slash_path(&path);
            add_relations(&mut fields, relations, &shared.values, config);
            context.insert("page", Value::from(fields));
            // Not among the inputs: which data files the template reads is
            // known only once it has run.
            let used = Used::default();
            context.insert(
                "data",
                Value::from_object(TemplateData::new(data_files.clone(), used.clone())),
            );
            let html = typeset_html::guard::catch(&format!("while rendering `{shown}`"), || {
                templates
                    .render(name, &Value::from(context))
                    .map(|html| crate::passes::dedupe_scripts(&html))
                    .map(|html| {
                        if config.build.minify {
                            typeset_html::minify(&html)
                        } else {
                            html
                        }
                    })
                    .map_err(|message| format!("{shown}: template `{name}`: {message}"))
            })
            .unwrap_or_else(|crash| {
                Err(format!("{shown}: {crash}; {}", typeset_html::guard::REPORT))
            })?;
            let html: Arc<str> = html.into();
            if let (Some(reuse), Some(inputs)) = (reuse, inputs) {
                let used = used.lock().expect("not poisoned");
                let used = used
                    .iter()
                    .map(|name| (name.clone(), data_files.hash(name)))
                    .collect();
                reuse.renders.keep(&url, inputs, used, html.clone());
            }
            html
        }
    };
    Ok(RenderedPage {
        path,
        url,
        sitemap,
        lastmod,
        alternates,
        search: sitemap && !not_found && matches!(job.kind, Kind::Page(_)),
        math,
        html,
    })
}

/// The translations of the generated pages: a collection's list in the
/// other languages, a taxonomy's, and a term's with the same slug.
fn generated_translations(
    compilation: &Compilation,
    config: &Config,
) -> HashMap<String, Vec<Translation>> {
    let mut groups: BTreeMap<String, Vec<Translation>> = BTreeMap::new();
    let mut add = |key: String, lang: &str, url: &str, title: &str| {
        groups.entry(key).or_default().push(Translation {
            lang: lang.to_owned(),
            url: url.to_owned(),
            title: Some(title.to_owned()),
            indexable: true,
        });
    };
    for c in &compilation.collections {
        let title = c.config.title.as_deref().unwrap_or(&c.name);
        add(format!("collection:{}", c.name), &c.lang, &c.url, title);
    }
    for t in &compilation.taxonomies {
        add(format!("taxonomy:{}", t.name), &t.lang, &t.url, t.title());
        for term in &t.terms {
            let key = format!("term:{}/{}", t.name, term.slug);
            add(key, &t.lang, &term.url, &term.name);
        }
    }
    let mut out = HashMap::new();
    for members in groups.values() {
        for member in members {
            let mut others: Vec<Translation> = members
                .iter()
                .filter(|other| other.lang != member.lang)
                .cloned()
                .collect();
            others.sort_by_key(|t| config.languages.iter().position(|l| *l == t.lang));
            out.insert(member.url.clone(), others);
        }
    }
    out
}

/// The page in every language for `hreflang`: itself, its indexable
/// translations and `x-default` (the default language's version). Empty
/// if no translation is indexable.
fn alternates(
    lang: &str,
    permalink: &str,
    translations: &[Translation],
    config: &Config,
) -> Vec<(String, String)> {
    let full = |url: &str| {
        config
            .base_url
            .join(url.trim_start_matches('/'))
            .map(String::from)
            .unwrap_or_default()
    };
    let mut all: Vec<(String, String)> = translations
        .iter()
        .filter(|t| t.indexable)
        .map(|t| (t.lang.clone(), full(&t.url)))
        .collect();
    if all.is_empty() {
        return all;
    }
    all.push((lang.to_owned(), permalink.to_owned()));
    all.sort_by_key(|(l, _)| config.languages.iter().position(|known| known == l));
    if let Some((_, url)) = all.iter().find(|(l, _)| *l == config.default_lang) {
        all.push(("x-default".to_owned(), url.clone()));
    }
    all
}

/// Where a language's 404 page is: `/404.html`, `/en/404.html`.
fn not_found_url(lang: &str, config: &Config) -> String {
    if lang == config.default_lang {
        format!("/{}", route::NOT_FOUND)
    } else {
        format!("/{lang}/{}", route::NOT_FOUND)
    }
}

/// Name and full URL of the pages above `url`, from the language's home
/// page (named after the site) down; folders that are no page are left out.
fn ancestors(
    url: &str,
    lang: &str,
    home_url: &str,
    names: &HashMap<String, String>,
    config: &Config,
) -> Vec<(String, String)> {
    let full = |url: &str| {
        config
            .base_url
            .join(url.trim_start_matches('/'))
            .map(String::from)
            .unwrap_or_default()
    };
    if url == home_url || !url.starts_with(home_url) {
        return Vec::new();
    }
    let mut out = vec![(config.title(lang).to_owned(), full(home_url))];
    let mut prefix = home_url.to_owned();
    let rest = url[home_url.len()..].trim_end_matches('/');
    let segments: Vec<&str> = rest.split('/').collect();
    for segment in &segments[..segments.len().saturating_sub(1)] {
        prefix.push_str(segment);
        prefix.push('/');
        if let Some(name) = names.get(&prefix) {
            out.push((name.clone(), full(&prefix)));
        }
    }
    out
}

/// A taxonomy as templates see it.
fn taxonomy_json(taxonomy: &Taxonomy, config: &Config) -> Json {
    let base = data::base_path(config);
    json!({
        "name": taxonomy.name,
        "title": taxonomy.title(),
        "lang": taxonomy.lang,
        "url": format!("{base}{}", taxonomy.url),
        "terms": taxonomy.terms.iter().map(|term| json!({
            "name": term.name,
            "slug": term.slug,
            "url": format!("{base}{}", term.url),
            "count": term.pages.len(),
        })).collect::<Vec<_>>(),
    })
}
