//! A loaded site and the compilation of all its pages.
//!
//! Pages are compiled in parallel. Afterwards each page gets its final URL
//! (with the frontmatter's `slug`), URLs are checked for conflicts and the
//! site index is built from the frontmatters. Every problem of every page is
//! collected; nothing stops at the first error.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::path::{Path, PathBuf};

use rayon::prelude::*;
use serde::Serialize;
use tfw_typst::{Diagnostic, Environment, EnvironmentError, EnvironmentOptions, SiteData};

use crate::collections::{self, Collection, CollectionDef};
use crate::config::{Config, ConfigError, LoadOptions};
use crate::discover::{Content, DiscoverError, Source, discover};
use crate::meta::PageMeta;
use crate::templates::{self, Templates};
use crate::{data, links, route};
use minijinja::Value as TemplateValue;
use minijinja::value::Serde;

/// How to load a site.
#[derive(Debug, Clone, Default)]
pub struct SiteOptions {
    /// Profile, environment variables and command-line settings.
    pub config: LoadOptions,
    /// Never download packages.
    pub offline: bool,
    /// Also use fonts installed on this system.
    pub system_fonts: bool,
    /// Fixed current time as a Unix timestamp, for reproducible builds.
    pub now: Option<i64>,
    /// How many pages to compile at once; `None` uses every CPU core.
    pub jobs: Option<usize>,
}

/// Why a site could not be loaded.
#[derive(Debug)]
pub enum LoadError {
    Config(ConfigError),
    Content(Vec<DiscoverError>),
    Environment(EnvironmentError),
    Templates(Vec<String>),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(err) => err.fmt(f),
            Self::Content(errors) => {
                for (i, err) in errors.iter().enumerate() {
                    if i > 0 {
                        f.write_str("\n")?;
                    }
                    err.fmt(f)?;
                }
                Ok(())
            }
            Self::Environment(err) => err.fmt(f),
            Self::Templates(errors) => f.write_str(&errors.join("\n")),
        }
    }
}

impl std::error::Error for LoadError {}

/// A site: its configuration, its pages and the Typst environment.
pub struct Site {
    pub config: Config,
    pub content: Content,
    env: Environment,
    templates: Templates,
    collection_defs: Vec<CollectionDef>,
    jobs: Option<usize>,
}

/// A page as a complete HTML document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedPage {
    /// The source file, relative to the site root; for a generated list
    /// page, the collection's folder.
    pub path: PathBuf,
    /// The URL, relative to `base_url`.
    pub url: String,
    pub html: String,
}

/// The result of rendering the compiled pages with their templates.
#[derive(Debug)]
pub struct Rendering {
    /// The pages that rendered, in path order.
    pub pages: Vec<RenderedPage>,
    pub errors: Vec<Diagnostic>,
}

/// A successfully compiled page.
#[derive(Debug, Clone)]
pub struct CompiledPage {
    pub source: Source,
    /// The final URL, after the frontmatter's `slug`.
    pub url: String,
    pub meta: PageMeta,
    pub page: tfw_typst::Page,
}

/// The result of compiling every page.
#[derive(Debug)]
pub struct Compilation {
    /// The pages that compiled, in path order.
    pub pages: Vec<CompiledPage>,
    pub index: SiteIndex,
    /// Collections per language, by name; their pages are positions in
    /// `index.pages`.
    pub collections: Vec<Collection>,
    /// Errors of all pages; if any, the site must not be published.
    pub errors: Vec<Diagnostic>,
    pub warnings: Vec<Diagnostic>,
}

impl Compilation {
    /// Whether every page compiled without errors.
    pub fn succeeded(&self) -> bool {
        self.errors.is_empty()
    }
}

/// What every page can know about the others.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct SiteIndex {
    /// All pages, in URL order.
    pub pages: Vec<IndexEntry>,
}

/// A page in the site index.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct IndexEntry {
    /// The source file, relative to the site root, with `/` separators.
    pub path: String,
    pub url: String,
    pub lang: String,
    pub title: Option<String>,
    pub date: Option<String>,
    pub updated: Option<String>,
    pub summary: Option<String>,
    pub draft: bool,
    pub weight: i64,
    pub translation_key: Option<String>,
    pub terms: BTreeMap<String, Vec<String>>,
    /// The whole frontmatter, free fields included.
    pub frontmatter: serde_json::Map<String, serde_json::Value>,
}

impl Site {
    /// Loads `site.toml`, finds the pages and prepares Typst.
    pub fn load(root: &Path, options: &SiteOptions) -> Result<Self, LoadError> {
        let config = Config::load(root, &options.config).map_err(LoadError::Config)?;
        let content = discover(root, &config).map_err(LoadError::Content)?;
        let collection_defs = collections::load(root, &content).map_err(LoadError::Content)?;
        let mut env_options = EnvironmentOptions::new(root);
        env_options.system_fonts = options.system_fonts;
        env_options.packages.online = !options.offline;
        env_options.now = options.now;
        let env = Environment::new(&env_options).map_err(LoadError::Environment)?;
        let templates = Templates::load(root, &config).map_err(LoadError::Templates)?;
        Ok(Self {
            config,
            content,
            env,
            templates,
            collection_defs,
            jobs: options.jobs,
        })
    }

    /// Compiles every page in two passes and builds the site index.
    ///
    /// Pass 1 compiles every page with provisional site data: the index
    /// lists all pages with their paths, languages and URLs before `slug`s,
    /// but no frontmatter. Pass 2 compiles the pages that used `page()` or
    /// `pages()` again, with the index built from pass 1. A page that failed
    /// in pass 1 and used the site data gets its second chance in pass 2,
    /// but it is missing from the index the other pages see.
    pub fn compile(&self) -> Compilation {
        self.in_pool(|| self.compile_passes())
    }

    /// Renders every compiled page with its template: the frontmatter's
    /// `template`, or `page.html`.
    pub fn render(&self, compilation: &Compilation) -> Rendering {
        self.in_pool(|| self.render_pages(compilation))
    }

    /// Runs `f` on a thread pool of `--jobs` threads, if limited.
    fn in_pool<T: Send>(&self, f: impl FnOnce() -> T + Send) -> T {
        match self.jobs.and_then(|jobs| {
            rayon::ThreadPoolBuilder::new()
                .num_threads(jobs)
                .build()
                .ok()
        }) {
            Some(pool) => pool.install(f),
            None => f(),
        }
    }

    fn render_pages(&self, compilation: &Compilation) -> Rendering {
        let config = &self.config;
        let entries: Vec<serde_json::Value> = compilation
            .index
            .pages
            .iter()
            .map(|entry| data::entry(entry, config))
            .collect();
        let shared = Shared {
            site: TemplateValue::from(Serde(data::site_value(config))),
            pages: TemplateValue::from(Serde(&entries)),
            collections: config
                .languages
                .iter()
                .map(|lang| {
                    let map: BTreeMap<&str, Vec<&serde_json::Value>> = compilation
                        .collections
                        .iter()
                        .filter(|c| &c.lang == lang)
                        .map(|c| {
                            (
                                c.name.as_str(),
                                c.pages.iter().map(|&i| &entries[i]).collect(),
                            )
                        })
                        .collect();
                    (lang.clone(), TemplateValue::from(Serde(map)))
                })
                .collect(),
            entries: &entries,
        };
        let positions: HashMap<&str, usize> = compilation
            .index
            .pages
            .iter()
            .enumerate()
            .map(|(i, entry)| (entry.path.as_str(), i))
            .collect();

        // Every output page: compiled pages (list pages once per list page)
        // and generated list pages.
        let mut jobs: Vec<Job<'_>> = Vec::new();
        for page in &compilation.pages {
            let path = slash_path(&page.source.path);
            let collection = compilation
                .collections
                .iter()
                .find(|c| c.list_page.as_ref() == Some(&page.source.path));
            let job = |number| Job {
                entry: Some(positions[path.as_str()]),
                page: Some(page),
                collection,
                number,
            };
            match collection {
                Some(c) => jobs.extend((1..=c.page_count()).map(job)),
                None => jobs.push(job(1)),
            }
        }
        for collection in compilation
            .collections
            .iter()
            .filter(|c| c.list_page.is_none())
        {
            jobs.extend((1..=collection.page_count()).map(|number| Job {
                entry: None,
                page: None,
                collection: Some(collection),
                number,
            }));
        }

        let results: Vec<Result<RenderedPage, String>> = jobs
            .par_iter()
            .map(|job| self.render_job(job, &shared))
            .collect();
        let mut pages = Vec::new();
        let mut errors = Vec::new();
        for result in results {
            match result {
                Ok(page) => pages.push(page),
                Err(message) => errors.push(Diagnostic::error(message)),
            }
        }
        Rendering { pages, errors }
    }

    fn render_job(&self, job: &Job<'_>, shared: &Shared<'_>) -> Result<RenderedPage, String> {
        let config = &self.config;
        let (path, lang, url) = match (job.page, job.collection) {
            (Some(page), _) => (
                page.source.path.clone(),
                page.source.lang.clone(),
                page.url.clone(),
            ),
            (None, Some(c)) => (c.path.clone(), c.lang.clone(), c.url.clone()),
            (None, None) => unreachable!("a job has a page or a collection"),
        };
        let url = match job.collection {
            Some(c) => c.page_url(job.number),
            None => url,
        };
        let name = job
            .page
            .and_then(|page| page.meta.template.as_deref())
            .or_else(|| job.collection.and_then(|c| c.config.template.as_deref()))
            .unwrap_or(if job.collection.is_some() {
                collections::DEFAULT_TEMPLATE
            } else {
                templates::DEFAULT_TEMPLATE
            });

        // `page`: the index entry, or for a generated list page what is
        // known about it.
        let mut fields: BTreeMap<String, TemplateValue> = BTreeMap::new();
        match job.entry {
            Some(i) => {
                if let serde_json::Value::Object(map) = &shared.entries[i] {
                    for (key, value) in map {
                        fields.insert(key.clone(), TemplateValue::from(Serde(value)));
                    }
                }
            }
            None => {
                let c = job.collection.expect("generated pages are list pages");
                for (key, value) in [
                    (
                        "path",
                        TemplateValue::from(format!("/{}/", slash_path(&c.path))),
                    ),
                    ("lang", TemplateValue::from(c.lang.clone())),
                    ("title", TemplateValue::from(c.config.title.clone())),
                    ("date", TemplateValue::from(())),
                    ("updated", TemplateValue::from(())),
                    ("summary", TemplateValue::from(())),
                    ("draft", TemplateValue::from(false)),
                    ("weight", TemplateValue::from(0)),
                    ("translation_key", TemplateValue::from(())),
                    (
                        "terms",
                        TemplateValue::from(BTreeMap::<String, Vec<String>>::new()),
                    ),
                    (
                        "frontmatter",
                        TemplateValue::from(BTreeMap::<String, String>::new()),
                    ),
                ] {
                    fields.insert(key.into(), value);
                }
            }
        }
        let base = data::base_path(config);
        fields.insert("url".into(), TemplateValue::from(format!("{base}{url}")));
        let permalink = config
            .base_url
            .join(url.trim_start_matches('/'))
            .map(String::from)
            .unwrap_or_default();
        fields.insert("permalink".into(), TemplateValue::from(permalink));
        let content = job
            .page
            .map(|page| tfw_html::serialize(&page.page.body))
            .unwrap_or_default();
        fields.insert("content".into(), TemplateValue::from_safe_string(content));

        let mut context = BTreeMap::from([
            ("site", shared.site.clone()),
            ("page", TemplateValue::from(fields)),
            ("pages", shared.pages.clone()),
            (
                "collections",
                shared.collections.get(&lang).cloned().unwrap_or_default(),
            ),
            ("lang", TemplateValue::from(lang)),
        ]);
        if let Some(c) = job.collection {
            let items = |indices: &[usize]| -> Vec<&serde_json::Value> {
                indices.iter().map(|&i| &shared.entries[i]).collect()
            };
            let total = c.page_count();
            let page_url = |number: usize| format!("{base}{}", c.page_url(number));
            context.insert(
                "collection",
                TemplateValue::from(Serde(serde_json::json!({
                    "name": c.name,
                    "lang": c.lang,
                    "url": page_url(1),
                    "title": c.config.title,
                    "pages": items(&c.pages),
                }))),
            );
            context.insert(
                "paginator",
                TemplateValue::from(Serde(serde_json::json!({
                    "number": job.number,
                    "total": total,
                    "pages": items(c.page_items(job.number)),
                    "urls": (1..=total).map(page_url).collect::<Vec<_>>(),
                    "previous": (job.number > 1).then(|| page_url(job.number - 1)),
                    "next": (job.number < total).then(|| page_url(job.number + 1)),
                }))),
            );
        }

        self.templates
            .render(name, &TemplateValue::from(context))
            .map(|html| RenderedPage {
                path: path.clone(),
                url,
                html,
            })
            .map_err(|message| format!("{}: template `{name}`: {message}", path.display()))
    }

    fn compile_passes(&self) -> Compilation {
        let config = &self.config;
        let site = data::site(config);
        let sources = &self.content.pages;

        // Pass 1.
        let provisional: Vec<IndexEntry> = sources
            .iter()
            .map(|source| IndexEntry::provisional(source, config))
            .collect();
        let by_path: HashMap<String, &Source> = sources
            .iter()
            .map(|source| (slash_path(&source.path), source))
            .collect();
        let groups = collections::build(&self.collection_defs, &provisional, &by_path, config);
        let index = data::index(&provisional, &groups, config);
        let mut results: Vec<PageResult> = sources
            .par_iter()
            .zip(&provisional)
            .map(|(source, entry)| {
                let page = data::entry(entry, config).to_string().into();
                let data = SiteData {
                    site: site.clone(),
                    page,
                    index: index.clone(),
                };
                self.compile_page(source, &data)
            })
            .collect();

        // Pass 2, with the index of pass 1.
        let first: Vec<CompiledPage> = results
            .iter()
            .filter_map(|result| result.page.as_ref().ok().cloned())
            .collect();
        let entries = SiteIndex::new(&first).pages;
        let groups = collections::build(&self.collection_defs, &entries, &by_path, config);
        let index = data::index(&entries, &groups, config);
        let again: Vec<usize> = (0..results.len())
            .filter(|&i| results[i].read_index)
            .collect();
        let second: Vec<(usize, PageResult)> = again
            .par_iter()
            .map(|&i| {
                let source = &sources[i];
                let path = slash_path(&source.path);
                let entry = entries
                    .iter()
                    .find(|entry| entry.path == path)
                    .unwrap_or(&provisional[i]);
                let data = SiteData {
                    site: site.clone(),
                    page: data::entry(entry, config).to_string().into(),
                    index: index.clone(),
                };
                (i, self.compile_page(source, &data))
            })
            .collect();
        for (i, mut result) in second {
            // The frontmatter decides the URL and the index; if it depends on
            // the index itself, there is no consistent result.
            if let (Ok(before), Ok(after)) = (&results[i].page, &result.page)
                && before.page.frontmatter != after.page.frontmatter
            {
                result.page = Err(vec![Diagnostic::error(format!(
                    "{}: the frontmatter changes with the site data; it must not use \
                     `page()` or `pages()`",
                    sources[i].path.display()
                ))]);
            }
            results[i] = result;
        }

        let mut pages = Vec::new();
        let mut errors = Vec::new();
        let mut warnings = Vec::new();
        for result in results {
            warnings.extend(result.warnings);
            match result.page {
                Ok(page) => pages.push(page),
                Err(page_errors) => errors.extend(page_errors),
            }
        }

        let index = SiteIndex::new(&pages);
        let groups = collections::build(&self.collection_defs, &index.pages, &by_path, config);

        // Pages, generated list pages and further pages of paginated lists.
        let mut urls: Vec<(String, PathBuf)> = pages
            .iter()
            .map(|page| (page.url.clone(), page.source.path.clone()))
            .collect();
        for collection in &groups {
            let first = if collection.list_page.is_some() { 2 } else { 1 };
            for number in first..=collection.page_count() {
                urls.push((collection.page_url(number), collection.path.clone()));
            }
        }
        let conflicts = route::conflicts(urls.iter().map(|(url, path)| (url.as_str(), path)));
        errors.extend(
            conflicts
                .iter()
                .map(|conflict| Diagnostic::error(conflict.to_string())),
        );

        let base = data::base_path(config);
        let hrefs: HashMap<PathBuf, String> = pages
            .iter()
            .map(|page| (page.source.path.clone(), format!("{base}{}", page.url)))
            .collect();
        for page in &mut pages {
            for message in links::resolve(&mut page.page.body, &page.source.path, &hrefs) {
                errors.push(Diagnostic::error(format!(
                    "{}: {message}",
                    page.source.path.display()
                )));
            }
        }

        Compilation {
            pages,
            index,
            collections: groups,
            errors,
            warnings,
        }
    }

    fn compile_page(&self, source: &Source, data: &SiteData) -> PageResult {
        let compiled = self.env.compile_page_with(&source.path, data);
        let read_index = compiled.read_index;
        let warnings = compiled.warnings;
        let page = match compiled.output {
            Ok(page) => page,
            Err(errors) => {
                return PageResult {
                    page: Err(errors),
                    warnings,
                    read_index,
                };
            }
        };
        let error = |message: String| PageResult {
            page: Err(vec![Diagnostic::error(format!(
                "{}: {message}",
                source.path.display()
            ))]),
            warnings: warnings.clone(),
            read_index,
        };
        let meta = match PageMeta::new(&page.frontmatter, &self.config) {
            Ok(meta) => meta,
            Err(message) => return error(message),
        };
        if let Some(lang) = &meta.lang
            && *lang != source.lang
        {
            return error(format!(
                "the frontmatter says `lang: \"{lang}\"`, but the page's language is `{}`; \
                 the language comes from the language folder or file name (`page.{lang}.typ`)",
                source.lang
            ));
        }
        let url = match route::url(source, meta.slug.as_deref(), &self.config) {
            Ok(url) => url,
            Err(message) => return error(message),
        };
        PageResult {
            page: Ok(CompiledPage {
                source: source.clone(),
                url,
                meta,
                page,
            }),
            warnings,
            read_index,
        }
    }
}

/// Template values shared by all pages.
struct Shared<'a> {
    site: TemplateValue,
    pages: TemplateValue,
    /// `collections` per language.
    collections: HashMap<String, TemplateValue>,
    /// The JSON of each index entry.
    entries: &'a [serde_json::Value],
}

/// One output page to render.
struct Job<'a> {
    /// Position in the site index; `None` for a generated list page.
    entry: Option<usize>,
    page: Option<&'a CompiledPage>,
    /// The collection, if this is one of its list pages.
    collection: Option<&'a Collection>,
    /// The list page number, 1-based.
    number: usize,
}

struct PageResult {
    page: Result<CompiledPage, Vec<Diagnostic>>,
    warnings: Vec<Diagnostic>,
    /// Whether the page used `page()` or `pages()`.
    read_index: bool,
}

impl IndexEntry {
    /// What is known about a page before it is compiled.
    fn provisional(source: &Source, config: &Config) -> Self {
        Self {
            path: slash_path(&source.path),
            url: route::url(source, None, config).unwrap_or_default(),
            lang: source.lang.clone(),
            title: None,
            date: None,
            updated: None,
            summary: None,
            draft: false,
            weight: 0,
            translation_key: None,
            terms: BTreeMap::new(),
            frontmatter: serde_json::Map::new(),
        }
    }
}

impl SiteIndex {
    fn new(pages: &[CompiledPage]) -> Self {
        let mut entries: Vec<IndexEntry> = pages
            .iter()
            .map(|page| IndexEntry {
                path: slash_path(&page.source.path),
                url: page.url.clone(),
                lang: page.source.lang.clone(),
                title: page.meta.title.clone(),
                date: page.meta.date.clone(),
                updated: page.meta.updated.clone(),
                summary: page.meta.summary.clone(),
                draft: page.meta.draft,
                weight: page.meta.weight,
                translation_key: page.meta.translation_key.clone(),
                terms: page.meta.terms.clone(),
                frontmatter: page.page.frontmatter.clone(),
            })
            .collect();
        entries.sort_by(|a, b| a.url.cmp(&b.url).then_with(|| a.path.cmp(&b.path)));
        Self { pages: entries }
    }
}

/// A relative path with `/` separators on every system.
fn slash_path(path: &Path) -> String {
    let parts: Vec<String> = path
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    parts.join("/")
}
