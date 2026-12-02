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
    jobs: Option<usize>,
}

/// A page as a complete HTML document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedPage {
    /// The source file, relative to the site root.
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
        let site = TemplateValue::from(Serde(data::site_value(config)));
        let entries: HashMap<&str, &IndexEntry> = compilation
            .index
            .pages
            .iter()
            .map(|entry| (entry.path.as_str(), entry))
            .collect();
        let all: Vec<serde_json::Value> = compilation
            .index
            .pages
            .iter()
            .map(|entry| data::entry(entry, config))
            .collect();
        let all = TemplateValue::from(Serde(all));

        let results: Vec<Result<RenderedPage, String>> = compilation
            .pages
            .par_iter()
            .map(|page| {
                let path = slash_path(&page.source.path);
                let entry = entries[path.as_str()];
                let name = page
                    .meta
                    .template
                    .as_deref()
                    .unwrap_or(templates::DEFAULT_TEMPLATE);
                let context = minijinja::context! {
                    site => site.clone(),
                    page => self.page_value(entry, page),
                    pages => all.clone(),
                    lang => page.source.lang.clone(),
                };
                self.templates
                    .render(name, &context)
                    .map(|html| RenderedPage {
                        path: page.source.path.clone(),
                        url: page.url.clone(),
                        html,
                    })
                    .map_err(|message| {
                        format!(
                            "{}: template `{name}`: {message}",
                            page.source.path.display()
                        )
                    })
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
        Rendering { pages, errors }
    }

    /// `page` in templates: the fields of `pages` items, plus `permalink`
    /// (the full URL) and `content` (the HTML of the body).
    fn page_value(&self, entry: &IndexEntry, page: &CompiledPage) -> TemplateValue {
        let mut fields: BTreeMap<String, TemplateValue> = BTreeMap::new();
        if let serde_json::Value::Object(map) = data::entry(entry, &self.config) {
            for (key, value) in map {
                fields.insert(key, TemplateValue::from(Serde(value)));
            }
        }
        let permalink = self
            .config
            .base_url
            .join(page.url.trim_start_matches('/'))
            .map(String::from)
            .unwrap_or_default();
        fields.insert("permalink".into(), TemplateValue::from(permalink));
        fields.insert(
            "content".into(),
            TemplateValue::from_safe_string(tfw_html::serialize(&page.page.body)),
        );
        TemplateValue::from(fields)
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
        let index = data::index(&provisional, config);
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
        let index = data::index(&entries, config);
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

        let conflicts = route::conflicts(
            pages
                .iter()
                .map(|page| (page.url.as_str(), &page.source.path)),
        );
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

        let index = SiteIndex::new(&pages);
        Compilation {
            pages,
            index,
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
