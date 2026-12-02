//! A loaded site and the compilation of all its pages.
//!
//! Pages are compiled in parallel. Afterwards each page gets its final URL
//! (with the frontmatter's `slug`), URLs are checked for conflicts and the
//! site index is built from the frontmatters. Every problem of every page is
//! collected; nothing stops at the first error.

use std::fmt;
use std::path::Path;

use rayon::prelude::*;
use serde::Serialize;
use tfw_typst::{Diagnostic, Environment, EnvironmentError, EnvironmentOptions};

use crate::config::{Config, ConfigError, LoadOptions};
use crate::discover::{Content, DiscoverError, Source, discover};
use crate::meta::PageMeta;
use crate::route;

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
        }
    }
}

impl std::error::Error for LoadError {}

/// A site: its configuration, its pages and the Typst environment.
pub struct Site {
    pub config: Config,
    pub content: Content,
    env: Environment,
    jobs: Option<usize>,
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
    pub terms: std::collections::BTreeMap<String, Vec<String>>,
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
        Ok(Self {
            config,
            content,
            env,
            jobs: options.jobs,
        })
    }

    /// Compiles every page and builds the site index.
    pub fn compile(&self) -> Compilation {
        let results: Vec<PageResult> = match self.jobs {
            Some(jobs) => match rayon::ThreadPoolBuilder::new().num_threads(jobs).build() {
                Ok(pool) => pool.install(|| self.compile_all()),
                Err(_) => self.compile_all(),
            },
            None => self.compile_all(),
        };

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

        let index = SiteIndex::new(&pages);
        Compilation {
            pages,
            index,
            errors,
            warnings,
        }
    }

    fn compile_all(&self) -> Vec<PageResult> {
        self.content
            .pages
            .par_iter()
            .map(|source| self.compile_page(source))
            .collect()
    }

    fn compile_page(&self, source: &Source) -> PageResult {
        let compiled = self.env.compile_page(&source.path);
        let warnings = compiled.warnings;
        let page = match compiled.output {
            Ok(page) => page,
            Err(errors) => {
                return PageResult {
                    page: Err(errors),
                    warnings,
                };
            }
        };
        let error = |message: String| PageResult {
            page: Err(vec![Diagnostic::error(format!(
                "{}: {message}",
                source.path.display()
            ))]),
            warnings: warnings.clone(),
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
        }
    }
}

struct PageResult {
    page: Result<CompiledPage, Vec<Diagnostic>>,
    warnings: Vec<Diagnostic>,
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
