//! A loaded site and the compilation of all its pages.
//!
//! Pages are compiled in parallel. Afterwards each page gets its final URL
//! (with the frontmatter's `slug`), URLs are checked for conflicts and the
//! site index is built from the frontmatters. Every problem of every page is
//! collected; nothing stops at the first error.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rayon::prelude::*;
use serde::Serialize;
pub use typeset_assets::ASSETS_DIR;
use typeset_assets::{ImageOptions, ImageSet, VariantFormat, has_variants};
use typeset_typst::{
    Diagnostic, Environment, EnvironmentError, EnvironmentOptions, SiteData, SourceLocation,
};

use crate::build::Timings;
use crate::cache::{Cache, Details};
use crate::collections::{self, Collection, CollectionDef};
use crate::config::{Config, ConfigError, LoadOptions, Typecheck};
use crate::content_schema::{Targets, image_exists};
use crate::discover::{Content, DiscoverError, Source, discover};
use crate::hooks;
use crate::menus::{self, MenuPlace, Menus};
use crate::meta::PageMeta;
use crate::passes::{self, TocEntry};
use crate::problems::{FailedPage, PageProblem};
use crate::relations::{self, Link, Relations};
use crate::render::{self, Rendering};
use crate::reuse::{Renders, Reuse};
use crate::schema::{Context, Issue};
use crate::search::PendingSearch;
use crate::seo::{self, ImageRef};
use crate::taxonomies::{self, Taxonomy};
use crate::templates::Templates;
use crate::{data, links, route, sitemap};

/// The stack size of the threads that compile pages.
const STACK_SIZE: usize = 8 * 1024 * 1024;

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
    /// Use the page cache in `.typeset/cache/` (see [`crate::cache`]).
    pub cache: bool,
    /// Building for `typeset dev`: type errors in scripts are warnings, unless
    /// `[scripts] typecheck = "always"`.
    pub dev: bool,
    /// Run the build hooks of `[hooks]` ([`crate::hooks`]); off for
    /// `--no-hooks` and for commands that do not build.
    pub hooks: bool,
    /// The files changed since the last build of `typeset dev`, relative to
    /// the site, for the hooks (`TYPESET_CHANGED`).
    pub changed: Option<Vec<PathBuf>>,
}

/// Why a site could not be loaded.
#[derive(Debug)]
pub enum LoadError {
    Config(ConfigError),
    Content(Vec<DiscoverError>),
    Environment(EnvironmentError),
    Templates(Vec<String>),
    Theme(crate::theme::ThemeError),
    /// Bad `[theme.options]`, each with its line.
    ThemeOptions(Vec<String>),
    /// Broken data files ([`crate::data_files`]), each with its place.
    Data(Vec<String>),
}

impl LoadError {
    /// Every problem as a diagnostic of its own, with the line it is on
    /// where the message names one (`themes/docs/theme.toml:4:1: …`).
    /// `root` is the site's folder.
    pub fn diagnostics(&self, root: &Path) -> Vec<Diagnostic> {
        let messages = match self {
            Self::Content(errors) => errors.iter().map(ToString::to_string).collect(),
            Self::Templates(errors) | Self::ThemeOptions(errors) | Self::Data(errors) => {
                errors.clone()
            }
            Self::Config(_) | Self::Environment(_) | Self::Theme(_) => vec![self.to_string()],
        };
        messages
            .into_iter()
            .map(|message| located(root, &message).unwrap_or_else(|| Diagnostic::error(message)))
            .collect()
    }
}

/// `<file>:<line>:<column>: <message>` as a diagnostic that shows the line.
pub(crate) fn located(root: &Path, message: &str) -> Option<Diagnostic> {
    let mut parts = message.splitn(4, ':');
    let file = parts.next()?;
    let line: usize = parts.next()?.parse().ok()?;
    let column: usize = parts.next()?.parse().ok()?;
    let rest = parts.next()?.trim_start();
    let text = std::fs::read_to_string(root.join(file)).ok()?;
    let line_text = text.lines().nth(line.checked_sub(1)?)?.to_owned();
    if column == 0 || column > line_text.chars().count() + 1 {
        return None;
    }
    let mut diagnostic = Diagnostic::error(rest);
    diagnostic.location = Some(SourceLocation {
        file: file.to_owned(),
        line,
        column,
        line_text,
        length: 1,
    });
    Some(diagnostic)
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
            Self::Theme(err) => err.fmt(f),
            Self::ThemeOptions(errors) | Self::Data(errors) => f.write_str(&errors.join("\n")),
        }
    }
}

impl std::error::Error for LoadError {}

/// A site: its configuration, its pages and the Typst environment.
pub struct Site {
    /// The site's folder, with `site.toml`.
    pub root: PathBuf,
    pub config: Config,
    pub content: Content,
    pub(crate) env: Environment,
    pub(crate) templates: Templates,
    /// The theme of `site.toml`'s `theme`, if any.
    pub theme: Option<crate::theme::Theme>,
    /// Warnings about `[theme.options]`: renamed or deprecated settings.
    pub(crate) theme_warnings: Vec<String>,
    /// The files of `data/`.
    pub data_files: Arc<crate::data_files::DataFiles>,
    /// Lists that should have made pages, but are empty.
    pub(crate) item_warnings: Vec<String>,
    collection_defs: Vec<CollectionDef>,
    jobs: Option<usize>,
    pub(crate) use_cache: bool,
    /// Built for `typeset dev` ([`SiteOptions::dev`]).
    pub(crate) dev: bool,
    /// Never download (packages, TypeScript).
    pub(crate) offline: bool,
    /// The current time in UTC, `YYYY-MM-DDTHH:MM:SS`, for future pages.
    now: String,
    /// Run the `post_build` hooks ([`SiteOptions::hooks`]).
    pub(crate) hooks: bool,
    /// For the `post_build` hooks: [`SiteOptions::changed`].
    pub(crate) changed: Option<Vec<PathBuf>>,
    /// What the `pre_build` hooks did, before the site was read.
    pub(crate) pre_build: hooks::Ran,
}

/// Why a page is left out of the site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exclusion {
    /// `draft: true`, and drafts are not included.
    Draft,
    /// Dated after now, and future pages are not included.
    Future,
}

impl Exclusion {
    fn describe(self) -> &'static str {
        match self {
            Self::Draft => "a draft",
            Self::Future => "dated in the future",
        }
    }
}

/// A page that compiled but is left out of the site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExcludedPage {
    pub path: PathBuf,
    pub reason: Exclusion,
}

/// A successfully compiled page.
#[derive(Debug, Clone)]
pub struct CompiledPage {
    pub source: Source,
    /// The final URL, after the frontmatter's `slug`.
    pub url: String,
    pub meta: PageMeta,
    /// The page's HTML, after the site's passes (see [`crate::passes`]).
    pub page: typeset_typst::Page,
    /// The table of contents, from the headings.
    pub toc: Vec<TocEntry>,
    /// The full URL of the page's preview image (frontmatter `image`, else
    /// `[seo] image`), if any.
    pub image: Option<String>,
    /// Where its PDF version is published, relative to `base_url`, if it
    /// has one ([`crate::pdf`]).
    pub pdf: Option<String>,
    /// How many words it has.
    pub words: usize,
    /// Its links to the site.
    pub links: Vec<Link>,
    /// Whether it uses `page()`, `pages()` or the like: its contents are
    /// final only once all pages are known.
    pub reads_site_data: bool,
}

/// How [`Site::render_with`] makes the search index.
#[derive(Debug, Clone)]
pub enum SearchIndex {
    /// Before rendering returns.
    Now,
    /// Later, by whoever runs [`Rendering::pending_search`]: the site is
    /// published with these files of the last index meanwhile. Without
    /// them (the first build) it is made now. A stored index of the same
    /// pages is used right away.
    Later(Vec<SiteAsset>),
}

/// A file pages use (an image), as it is published.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteAsset {
    /// The URL, relative to `base_url`: `/news/photo.jpg`.
    pub url: String,
    pub data: Arc<[u8]>,
}

/// The result of compiling every page.
#[derive(Debug)]
pub struct Compilation {
    /// The pages that compiled, in path order.
    pub pages: Vec<CompiledPage>,
    pub index: SiteIndex,
    /// How each page of `index.pages` belongs with others.
    pub relations: Vec<Relations>,
    /// The menus of each language, with the pages that are in them.
    pub menus: Menus,
    /// Collections per language, by name; their pages are positions in
    /// `index.pages`.
    pub collections: Vec<Collection>,
    /// Taxonomies per language, with their terms.
    pub taxonomies: Vec<Taxonomy>,
    /// Files the pages use, each once, in URL order.
    pub assets: Vec<SiteAsset>,
    /// How many pages came from the page cache instead of being compiled.
    pub cached: u64,
    /// Pages left out: drafts and future pages, unless included.
    pub excluded: Vec<ExcludedPage>,
    /// Errors of all pages; if any, the site must not be published.
    pub errors: Vec<Diagnostic>,
    pub warnings: Vec<Diagnostic>,
    /// The pages that did not compile; their errors are also in `errors`.
    pub failed: Vec<FailedPage>,
    /// `page-link`s to pages that are not there; also in `errors`.
    pub page_problems: Vec<PageProblem>,
    /// How long each compilation phase and each page took.
    pub timings: Timings,
    /// The processed `assets/` folders (the theme's and the site's).
    pub processed_assets: typeset_assets::Assets,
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
    /// Kept out of search engines and the sitemap.
    pub noindex: bool,
    pub weight: i64,
    /// Minutes to read it. `None` while its text is not final (in what
    /// pages see of pages that read the site data).
    pub reading_time: Option<usize>,
    /// Only on the page itself, not in lists: it changes with every edit.
    #[serde(skip)]
    pub word_count: Option<usize>,
    #[serde(skip)]
    pub series_order: Option<i64>,
    #[serde(skip)]
    pub menu: Vec<MenuPlace>,
    pub translation_key: Option<String>,
    /// The same page in the site's other languages.
    pub translations: Vec<crate::translations::Translation>,
    /// The page's authors: its frontmatter `author`, else the site's
    /// `author`; empty if neither is set.
    pub authors: Vec<String>,
    pub terms: BTreeMap<String, Vec<String>>,
    /// The whole frontmatter, free fields included.
    pub frontmatter: serde_json::Map<String, serde_json::Value>,
}

impl Site {
    /// Loads `site.toml`, finds the pages and prepares Typst.
    pub fn load(root: &Path, options: &SiteOptions) -> Result<Self, LoadError> {
        let config = Config::load(root, &options.config).map_err(LoadError::Config)?;
        let theme = config
            .theme
            .as_deref()
            .map(|name| crate::theme::Theme::load(root, name))
            .transpose()
            .map_err(LoadError::Theme)?;
        let mut theme = theme;
        let mut theme_warnings = Vec::new();
        if let Some(theme) = &mut theme {
            let site_toml =
                std::fs::read_to_string(root.join(crate::config::CONFIG_FILE)).unwrap_or_default();
            let (errors, warnings) = theme.apply_options(&config.theme_options, &site_toml);
            if !errors.is_empty() {
                return Err(LoadError::ThemeOptions(errors));
            }
            theme_warnings = warnings;
        }
        // Before the site is read: a hook may make files it reads.
        let pre_build = if options.hooks {
            let context = hooks::Context {
                root,
                config: &config,
                dev: options.dev,
                offline: options.offline,
                changed: options.changed.as_deref(),
            };
            hooks::run(hooks::Stage::PreBuild, &context, None)
        } else {
            hooks::Ran::default()
        };
        let mut content = discover(root, &config).map_err(LoadError::Content)?;
        let collection_defs = collections::load(root, &content).map_err(LoadError::Content)?;
        let data_files =
            crate::data_files::DataFiles::load(root, theme.as_ref()).map_err(LoadError::Data)?;
        let item_warnings = crate::from_data::add_pages(root, &config, &mut content, &data_files)
            .map_err(LoadError::Content)?;
        let mut env_options = EnvironmentOptions::new(root);
        env_options.data_files = data_files.for_typst();
        env_options.system_fonts = options.system_fonts;
        env_options.packages.online = !options.offline;
        env_options.now = options.now;
        env_options.math = match config.build.math {
            crate::config::Math::Mathml => typeset_typst::MathOutput::MathMl,
            crate::config::Math::Svg => typeset_typst::MathOutput::Svg,
        };
        if let Some(theme) = &theme {
            env_options.theme_packages = crate::theme::typst_packages(root, theme);
        }
        let env = Environment::new(&env_options).map_err(LoadError::Environment)?;
        let templates =
            Templates::load(root, &config, theme.as_ref()).map_err(LoadError::Templates)?;
        Ok(Self {
            root: root.to_owned(),
            config,
            content,
            env,
            templates,
            theme,
            theme_warnings,
            data_files: Arc::new(data_files),
            item_warnings,
            collection_defs,
            jobs: options.jobs,
            offline: options.offline,
            use_cache: options.cache,
            dev: options.dev,
            hooks: options.hooks,
            changed: options.changed.clone(),
            pre_build,
            now: utc_timestamp(options.now.unwrap_or_else(|| {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |elapsed| elapsed.as_secs() as i64)
            })),
        })
    }

    /// Compiles every page in two passes and builds the site index.
    ///
    /// Pass 1 compiles every page with provisional site data: the index
    /// lists all pages with their paths, languages and URLs before `slug`s,
    /// but no frontmatter. Pass 2 compiles the pages that used `page()` or
    /// `pages()` again, with the index built from pass 1. A page that failed
    /// in pass 1 and used the site data gets its second chance in pass 2;
    /// if it compiles there, pass 3 compiles the pages that read the index
    /// once more, with an index that has it too.
    pub fn compile(&self) -> Compilation {
        self.in_pool(|| self.compile_passes())
    }

    /// Renders every compiled page with its template (the frontmatter's
    /// `template`, or `page.html`) and makes the feeds, the sitemap and
    /// `robots.txt`.
    pub fn render(&self, compilation: &Compilation) -> Rendering {
        self.render_with(compilation, SearchIndex::Now, None)
    }

    /// [`Site::render`], with the search index made as `search` says, and
    /// the pages whose inputs have not changed since the build that left
    /// `reuse` taken from there.
    pub fn render_with(
        &self,
        compilation: &Compilation,
        search: SearchIndex,
        reuse: Option<&Reuse>,
    ) -> Rendering {
        let renders = reuse.map(Renders::start);
        let static_dirs = self.static_dirs();
        let in_static = |url: &str| {
            static_dirs.iter().any(|dir| {
                self.root
                    .join(dir)
                    .join(url.trim_start_matches('/'))
                    .is_file()
            })
        };
        let mut rendering = self.in_pool(|| {
            render::render(
                &self.config,
                &render::Sources {
                    theme: self.theme.as_ref(),
                    templates: &self.templates,
                    data_files: &self.data_files,
                },
                compilation,
                &self.now,
                &in_static,
                renders.as_ref(),
            )
        });
        if let Some(renders) = renders {
            renders.finish(compilation.errors.is_empty() && rendering.errors.is_empty());
        }
        if self.config.build.search {
            let started = Instant::now();
            let pending = PendingSearch::new(
                data::base_path(&self.config).to_owned(),
                &rendering.pages,
                self.use_cache
                    .then(|| self.root.join(crate::cache::CACHE_DIR)),
                self.env.fingerprint(),
            );
            match search {
                SearchIndex::Later(previous) if !previous.is_empty() => match pending.stored() {
                    Some(files) => rendering.assets.extend(files),
                    None => {
                        rendering.assets.extend(previous);
                        rendering.pending_search = Some(pending);
                    }
                },
                _ => match pending.run() {
                    Ok(files) => rendering.assets.extend(files),
                    Err(message) => rendering.errors.push(Diagnostic::error(message)),
                },
            }
            rendering.search_time = started.elapsed();
        }
        // With scripts missing there are errors enough.
        if compilation.errors.is_empty() {
            let problems = crate::islands::check_props(
                &compilation.pages,
                &rendering.pages,
                &compilation.processed_assets,
                data::base_path(&self.config),
            );
            if self.type_check() == typeset_assets::TypeCheck::Warnings {
                let warnings = problems.into_iter().map(|mut problem| {
                    problem.severity = typeset_typst::Severity::Warning;
                    problem
                });
                rendering.warnings.extend(warnings);
            } else {
                rendering.errors.extend(problems);
            }
        }
        if rendering.pages.iter().any(|page| page.math) {
            rendering.assets.extend(crate::math::FILES.assets());
        }
        if rendering
            .pages
            .iter()
            .any(|page| crate::islands::has_islands(&page.html))
        {
            rendering.assets.push(crate::islands::runtime_asset());
        }
        if let Some((name, css)) = self.theme.as_ref().and_then(crate::theme::Theme::css_file) {
            rendering.assets.push(SiteAsset {
                url: format!("/{}/{name}", crate::math::DIR),
                data: css.into(),
            });
        }
        let static_robots = static_dirs
            .iter()
            .any(|dir| self.root.join(dir).join(sitemap::ROBOTS).exists());
        rendering.files.extend(sitemap::generate(
            &self.config,
            &rendering.pages,
            static_robots,
        ));
        rendering
    }

    /// Runs `f` on a thread pool of `--jobs` threads (by default one per
    /// core). Its threads have the stack of a program's main thread: deeply
    /// nested pages need more than a thread's usual 2 MiB.
    fn in_pool<T: Send>(&self, f: impl FnOnce() -> T + Send) -> T {
        match rayon::ThreadPoolBuilder::new()
            .num_threads(self.jobs.unwrap_or(0))
            .stack_size(STACK_SIZE)
            .build()
            .ok()
        {
            Some(pool) => pool.install(f),
            None => f(),
        }
    }

    fn compile_passes(&self) -> Compilation {
        let config = &self.config;
        let sites: HashMap<&str, Arc<str>> = config
            .languages
            .iter()
            .map(|lang| (lang.as_str(), data::site(config, self.theme.as_ref(), lang)))
            .collect();
        // Pages that read `site` are compiled again when any language's
        // changes.
        let all_sites: String = config
            .languages
            .iter()
            .map(|lang| &*sites[lang.as_str()])
            .collect::<Vec<_>>()
            .join("\n");
        let cache = self.use_cache.then(|| {
            Cache::new(
                &self.root,
                self.env.fingerprint(),
                &all_sites,
                self.env.data_hashes(),
            )
        });
        let cache = cache.as_ref();
        let sources = &self.content.pages;

        let started = Instant::now();
        let (processed_assets, asset_errors, asset_warnings) = self.process_assets();
        let assets_time = started.elapsed();

        // Pass 1.
        let started = Instant::now();
        let provisional: Vec<IndexEntry> = sources
            .iter()
            .map(|source| IndexEntry::provisional(source, config))
            .collect();
        let by_path: HashMap<String, &Source> = sources
            .iter()
            .map(|source| (slash_path(&source.path), source))
            .collect();
        let groups = collections::build(&self.collection_defs, &provisional, &by_path, config);
        let terms = taxonomies::build(&provisional, config);
        let (menus, _) = menus::build(&provisional, config);
        let index = data::index(&provisional, &groups, &terms, &menus, config, false);
        let mut results: Vec<PageResult> = sources
            .par_iter()
            .zip(&provisional)
            .map(|(source, entry)| {
                let page = data::page(entry, &Relations::default(), &[], config);
                let data = SiteData {
                    site: sites[source.lang.as_str()].clone(),
                    page,
                    index: index.clone(),
                    lang: Some(source.lang.clone()),
                    item: item_of(source),
                };
                self.compile_page(source, &data, cache, true)
            })
            .collect();

        let mut phases = vec![
            ("assets", assets_time),
            ("compile: pass 1", started.elapsed()),
        ];

        // Pass 2, with the index of pass 1.
        let started = Instant::now();
        // Pages left out take no part in the site data and need no second pass.
        let left_out = |result: &PageResult| {
            result
                .page
                .as_ref()
                .is_ok_and(|page| self.exclusion(&page.meta).is_some())
        };
        // Compiles the pages that read the index again, with the index of the
        // pages compiled so far.
        let index_pass = |results: &mut Vec<PageResult>, last: bool| {
            let compiled: Vec<&CompiledPage> = results
                .iter()
                .filter(|result| !left_out(result))
                .filter_map(|result| result.page.as_ref().ok())
                .collect();
            let entries = SiteIndex::new(&compiled, config, false).pages;
            let groups = collections::build(&self.collection_defs, &entries, &by_path, config);
            let terms = taxonomies::build(&entries, config);
            let (menus, _) = menus::build(&entries, config);
            let index = data::index(&entries, &groups, &terms, &menus, config, true);
            let relations = relations::build(&entries, &compiled, &groups, &terms, config);
            let positions: HashMap<&str, usize> = entries
                .iter()
                .enumerate()
                .map(|(i, entry)| (entry.path.as_str(), i))
                .collect();
            let again: Vec<usize> = (0..results.len())
                .filter(|&i| results[i].read_index && !left_out(&results[i]))
                .collect();
            let recompiled: Vec<(usize, PageResult)> = again
                .par_iter()
                .map(|&i| {
                    let source = &sources[i];
                    let path = slash_path(&source.path);
                    let page = match positions.get(path.as_str()) {
                        Some(&i) => data::page(&entries[i], &relations[i], &entries, config),
                        None => data::page(&provisional[i], &Relations::default(), &[], config),
                    };
                    let data = SiteData {
                        site: sites[source.lang.as_str()].clone(),
                        page,
                        index: index.clone(),
                        lang: Some(source.lang.clone()),
                        item: item_of(source),
                    };
                    (i, self.compile_page(source, &data, cache, false))
                })
                .collect();
            for (i, mut result) in recompiled {
                result.time += results[i].time;
                // The frontmatter decides the URL and the index; if it depends
                // on the index itself, there is no consistent result. (Of a
                // `partial` page it may also be somewhere else: pass 3.)
                if let (Ok(before), Ok(after)) = (&results[i].page, &result.page)
                    && before.page.frontmatter != after.page.frontmatter
                {
                    if results[i].partial && !last {
                        result.partial = true;
                        results[i] = result;
                        continue;
                    }
                    result.page = Err(vec![Diagnostic::error(format!(
                        "{}: the frontmatter changes with the site data; it must not use \
                         `page()` or `pages()`",
                        slash_path(&sources[i].path)
                    ))]);
                }
                results[i] = result;
            }
        };
        let failed: Vec<bool> = results.iter().map(|result| result.page.is_err()).collect();
        index_pass(&mut results, false);
        // Pass 3, only if a page failed in pass 1 (it read data that is not
        // there yet, such as a date) and compiled in pass 2: the index of
        // pass 2 lacked it. Frontmatter cannot depend on the site data, so
        // the index of pass 3 has every page and is final.
        let late = (0..results.len()).any(|i| {
            (failed[i] || results[i].partial) && results[i].page.is_ok() && !left_out(&results[i])
        });
        if late {
            index_pass(&mut results, true);
        }

        phases.push(("compile: pass 2", started.elapsed()));
        let started = Instant::now();
        let mut page_times: Vec<(PathBuf, Duration)> = sources
            .iter()
            .zip(&results)
            .map(|(source, result)| (source.path.clone(), result.time))
            .collect();
        page_times.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        let mut pages = Vec::new();
        let mut excluded_pages = Vec::new();
        let mut errors = asset_errors;
        let mut warnings = asset_warnings;
        let mut item_errors = ItemProblems::default();
        let mut item_warnings = ItemProblems::default();
        let mut failed = Vec::new();
        for (result, source) in results.into_iter().zip(sources) {
            item_warnings.add(source, result.warnings, &mut warnings);
            match result.page {
                Ok(page) => match self.exclusion(&page.meta) {
                    Some(reason) => excluded_pages.push((page, reason)),
                    None => pages.push(page),
                },
                Err(page_errors) => {
                    failed.push(self.failed_page(source, page_errors.clone()));
                    item_errors.add(source, page_errors, &mut errors);
                }
            }
        }
        item_errors.describe(self, &mut errors);
        item_warnings.describe(self, &mut warnings);

        let complete: Vec<&CompiledPage> = pages.iter().collect();
        let index = SiteIndex::new(&complete, config, true);
        errors.extend(
            crate::translations::conflicts(&pages)
                .into_iter()
                .map(Diagnostic::error),
        );
        let groups = collections::build(&self.collection_defs, &index.pages, &by_path, config);
        let terms = taxonomies::build(&index.pages, config);
        let relations = relations::build(&index.pages, &complete, &groups, &terms, config);

        let (menus, menu_problems) = menus::build(&index.pages, config);
        for problem in menu_problems {
            let path = &index.pages[problem.page].path;
            let mut found = self.menu_problem(by_path[path], &problem.message);
            if problem.warning {
                found.severity = typeset_typst::Severity::Warning;
                warnings.push(found);
            } else {
                errors.push(found);
            }
        }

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
        for taxonomy in &terms {
            let path = PathBuf::from(format!("taxonomy `{}`", taxonomy.name));
            urls.push((taxonomy.url.clone(), path.clone()));
            for term in &taxonomy.terms {
                for number in 1..=term.page_count(taxonomy) {
                    urls.push((term.page_url(number), path.clone()));
                }
            }
        }
        errors.extend(self.broken_references(
            &pages,
            &excluded_pages,
            &failed,
            &urls,
            &index,
            &groups,
        ));
        // A page made from data has no file: say what it is made from.
        for (_, path) in &mut urls {
            let item = by_path
                .get(&slash_path(path))
                .and_then(|source| source.item.as_ref());
            if let Some(item) = item {
                let data = slash_path(&item.data);
                *path = format!("{} (from {data})", slash_path(path)).into();
            }
        }
        let conflicts = route::conflicts(urls.iter().map(|(url, path)| (url.as_str(), path)));
        errors.extend(
            conflicts
                .iter()
                .map(|conflict| Diagnostic::error(conflict.to_string())),
        );

        let base = data::base_path(config);
        let mut assets: BTreeMap<String, (Arc<[u8]>, Vec<PathBuf>)> = BTreeMap::new();
        // Each page's scripts and URLs, in parallel; errors in page order.
        let script_errors: Vec<Vec<Diagnostic>> = pages
            .par_iter_mut()
            .map(|page| {
                // The page's own scripts: `script()` and `scripts`.
                for script in &page.meta.scripts {
                    page.page.body.push(passes::script_placeholder(script));
                }
                let errors = passes::scripts(&mut page.page.body, &processed_assets)
                    .into_iter()
                    .map(|logical| {
                        let hint = if crate::templates::is_typescript(&logical) {
                            format!("there is no `assets/{logical}`, or it could not be compiled")
                        } else {
                            "only TypeScript files (`.ts`, `.tsx`) are scripts".into()
                        };
                        Diagnostic::error(format!(
                            "{}: script `{logical}`: {hint}",
                            slash_path(&page.source.path)
                        ))
                    })
                    .chain(passes::islands(
                        &mut page.page.body,
                        &page.page.islands,
                        &processed_assets,
                        page.meta.islands_load.as_deref(),
                    ))
                    .collect();
                let urls: HashMap<&str, String> = page
                    .page
                    .assets
                    .iter()
                    .map(|asset| (asset.src.as_str(), passes::asset_url(&asset.src)))
                    .collect();
                passes::root_relative(&mut page.page.body, base, &urls);
                errors
            })
            .collect();
        errors.extend(script_errors.into_iter().flatten());
        for page in &pages {
            for asset in &page.page.assets {
                let (data, users) = assets
                    .entry(passes::asset_url(&asset.src))
                    .or_insert_with(|| (asset.data.clone(), Vec::new()));
                if *data != asset.data {
                    // Two different files would be published at one URL.
                    users.push(page.source.path.clone());
                }
            }
        }
        for (url, (_, clashing)) in &assets {
            if !clashing.is_empty() {
                errors.push(Diagnostic::error(format!(
                    "different files would be published at `{url}`, used by: {}",
                    clashing
                        .iter()
                        .map(|path| slash_path(path))
                        .collect::<Vec<_>>()
                        .join(", ")
                )));
            }
        }

        // Smaller and AVIF versions of JPEG and PNG images.
        let images_started = Instant::now();
        let mut pictures = HashMap::new();
        for (url, result) in self.image_variants(&assets) {
            let set = match result {
                Ok(set) => set,
                Err(message) => {
                    warnings.push(Diagnostic::warning(format!(
                        "`{url}`: {message}; published without smaller versions"
                    )));
                    continue;
                }
            };
            let mut picture = passes::Picture {
                width: set.width,
                ..passes::Picture::default()
            };
            for variant in set.variants {
                let variant_url = passes::variant_url(&url, &variant);
                if assets.contains_key(&variant_url) {
                    errors.push(Diagnostic::error(format!(
                        "the smaller version `{variant_url}` of the image `{url}` would \
                         replace another file; rename one of them"
                    )));
                    continue;
                }
                match variant.format {
                    VariantFormat::Avif => &mut picture.avif,
                    VariantFormat::Original => &mut picture.original,
                }
                .push((variant_url.clone(), variant.width));
                assets.insert(variant_url, (variant.data, Vec::new()));
            }
            pictures.insert(format!("{base}{url}"), picture);
        }
        if !pictures.is_empty() {
            for page in &mut pages {
                passes::pictures(&mut page.page.body, base, &pictures);
            }
        }
        let images_time = images_started.elapsed();

        // Open Graph images of pages without their own.
        let og_started = Instant::now();
        let mut og_images: HashMap<PathBuf, String> = HashMap::new();
        let want_pdf = pages
            .iter()
            .any(|page| crate::pdf::wanted(&page.source, &page.meta, config));
        // What `@typeset/web` gives Open Graph and PDF templates about a page.
        let all = (config.build.og_images || want_pdf)
            .then(|| data::index(&index.pages, &groups, &terms, &menus, config, true));
        let entries: HashMap<&str, usize> = index
            .pages
            .iter()
            .enumerate()
            .map(|(i, entry)| (entry.path.as_str(), i))
            .collect();
        let site_data = |page: &CompiledPage| SiteData {
            site: sites[page.source.lang.as_str()].clone(),
            page: entries
                .get(slash_path(&page.source.path).as_str())
                .map_or_else(
                    || "{}".into(),
                    |&i| data::page(&index.pages[i], &relations[i], &index.pages, config),
                ),
            index: all.clone().unwrap_or_default(),
            lang: Some(page.source.lang.clone()),
            item: item_of(&page.source),
        };
        if config.build.og_images {
            let template = crate::og::template(&self.root, self.theme.as_ref());
            let made: Vec<_> = pages
                .par_iter()
                .filter(|page| page.meta.image.is_none() && !route::is_not_found(&page.source))
                .map(|page| {
                    let path = slash_path(&page.source.path);
                    let data = site_data(page);
                    let image =
                        crate::og::image(&self.env, template.as_deref(), cache, &page.url, &data);
                    (path, page.source.path.clone(), image)
                })
                .collect();
            let mut reported = HashSet::new();
            for (path, source, image) in made {
                match image {
                    Ok(image) => {
                        warnings.extend(image.warnings.into_iter().filter(|warning| {
                            reported.insert((warning.message.clone(), warning.location.clone()))
                        }));
                        if assets.contains_key(&image.url) {
                            errors.push(Diagnostic::error(format!(
                                "{path}: the Open Graph image would be published at `{}`, \
                                 where another file is",
                                image.url
                            )));
                            continue;
                        }
                        og_images.insert(
                            source,
                            config
                                .base_url
                                .join(image.url.trim_start_matches('/'))
                                .map(String::from)
                                .unwrap_or_default(),
                        );
                        assets.insert(image.url, (image.png, Vec::new()));
                    }
                    // A broken template fails every page the same way:
                    // each error once, with the first page it failed for.
                    Err(failures) => {
                        for mut error in failures {
                            if reported.insert((error.message.clone(), error.location.clone())) {
                                error.message =
                                    format!("Open Graph image of {path}: {}", error.message);
                                errors.push(error);
                            }
                        }
                    }
                }
            }
        }
        if config.build.og_images
            && let Some(cache) = cache
        {
            cache.made_prune(crate::cache::Made::OgImage);
        }
        let og_time = og_started.elapsed();

        // Preview images: files are published as they are, next to the
        // images of pages.
        let default_image = seo::default_image(config);
        for page in &mut pages {
            let reference = page
                .meta
                .image
                .as_deref()
                .map(|image| seo::image_ref(image, &page.source.path, config));
            page.image = match reference {
                None => og_images
                    .remove(&page.source.path)
                    .or_else(|| default_image.clone()),
                // Checked when the page was compiled.
                Some(Err(_)) => None,
                Some(Ok(ImageRef::Url(url))) => Some(url),
                Some(Ok(ImageRef::File(file))) => {
                    let url = passes::asset_url(&format!("/{file}"));
                    let data = match std::fs::read(self.root.join(&file)) {
                        Ok(data) => Arc::<[u8]>::from(data),
                        Err(err) => {
                            errors.push(Diagnostic::error(format!(
                                "{}: frontmatter field `image`: cannot read `{file}`: {err}",
                                slash_path(&page.source.path)
                            )));
                            continue;
                        }
                    };
                    match assets.get(&url) {
                        Some((published, _)) if *published != data => {
                            errors.push(Diagnostic::error(format!(
                                "{}: the preview image `{file}` would be published at `{url}`, \
                                 where another file is",
                                slash_path(&page.source.path)
                            )));
                        }
                        Some(_) => {}
                        None => {
                            assets.insert(url.clone(), (data, Vec::new()));
                        }
                    }
                    config
                        .base_url
                        .join(url.trim_start_matches('/'))
                        .ok()
                        .map(String::from)
                }
            };
        }

        let mut hrefs: HashMap<PathBuf, Result<String, &str>> = pages
            .iter()
            .map(|page| (page.source.path.clone(), Ok(format!("{base}{}", page.url))))
            .collect();
        for (page, reason) in &excluded_pages {
            hrefs.insert(page.source.path.clone(), Err(reason.describe()));
        }
        // Its own errors are enough: links to it are not broken.
        for page in &failed {
            hrefs.insert(page.source.path.clone(), Ok(format!("{base}{}", page.url)));
        }
        // `page-link` targets per page, as full URLs, for PDFs; resolved in
        // parallel, errors in page order.
        let resolved: Vec<_> = pages
            .par_iter_mut()
            .map(|page| {
                let mut resolved = Vec::new();
                let problems: Vec<PageProblem> = links::resolve(
                    &mut page.page.body,
                    &page.source.path,
                    &hrefs,
                    &mut resolved,
                )
                .into_iter()
                .map(|problem| PageProblem {
                    diagnostic: Diagnostic::error(format!(
                        "{}: {problem}",
                        slash_path(&page.source.path)
                    )),
                    pages: vec![page.url.clone()],
                    problem,
                })
                .collect();
                page.toc = passes::toc(&page.page.body);
                resolved.sort();
                resolved.dedup();
                let links: Vec<(String, String)> = resolved
                    .into_iter()
                    .filter_map(|(target, href)| {
                        let url = config.base_url.join(&href).ok()?;
                        Some((target, url.to_string()))
                    })
                    .collect();
                (problems, links)
            })
            .collect();
        let mut page_problems = Vec::new();
        let mut page_links: Vec<Vec<(String, String)>> = Vec::with_capacity(pages.len());
        for (problems, links) in resolved {
            page_problems.extend(problems);
            page_links.push(links);
        }
        errors.extend(page_problems.iter().map(|found| found.diagnostic.clone()));
        let links_time = started.elapsed() - images_time - og_time;

        // PDF versions of pages.
        let pdf_started = Instant::now();
        if want_pdf {
            let template = crate::pdf::template(&self.root, self.theme.as_ref());
            let made: Vec<_> = pages
                .par_iter()
                .zip(&page_links)
                .enumerate()
                .filter(|(_, (page, _))| crate::pdf::wanted(&page.source, &page.meta, config))
                .map(|(i, (page, links))| {
                    let data = site_data(page);
                    let url = crate::pdf::url(&page.url);
                    let input = crate::pdf::Input {
                        source: page.source.file(),
                        url: &page.url,
                        data: &data,
                        links,
                    };
                    let pdf =
                        crate::pdf::make(&self.env, template.as_deref(), cache, config, &input);
                    (i, url, pdf)
                })
                .collect();
            let mut reported = HashSet::new();
            for (i, url, pdf) in made {
                let path = slash_path(&pages[i].source.path);
                match pdf {
                    Ok(pdf) => {
                        warnings.extend(pdf.warnings.into_iter().filter(|warning| {
                            reported.insert((warning.message.clone(), warning.location.clone()))
                        }));
                        if assets.contains_key(&url) {
                            errors.push(Diagnostic::error(format!(
                                "{path}: the PDF would be published at `{url}`, \
                                 where another file is"
                            )));
                            continue;
                        }
                        assets.insert(url.clone(), (pdf.data, Vec::new()));
                        pages[i].pdf = Some(url);
                    }
                    // A broken template fails every page the same way.
                    Err(failures) => {
                        for mut error in failures {
                            if reported.insert((error.message.clone(), error.location.clone())) {
                                error.message = format!("PDF of {path}: {}", error.message);
                                errors.push(error);
                            }
                        }
                    }
                }
            }
        }
        if let Some(cache) = cache {
            cache.made_prune(crate::cache::Made::Pdf);
        }
        let pdf_time = pdf_started.elapsed();
        phases.push(("index, URLs and links", links_time));
        phases.push(("images", images_time));
        if config.build.og_images {
            phases.push(("open graph images", og_time));
        }
        if want_pdf {
            phases.push(("pdf", pdf_time));
        }

        Compilation {
            pages,
            index,
            relations,
            menus,
            assets: assets
                .into_iter()
                .map(|(url, (data, _))| SiteAsset { url, data })
                .collect(),
            collections: groups,
            taxonomies: terms,
            cached: cache.map_or(0, Cache::hits),
            excluded: excluded_pages
                .into_iter()
                .map(|(page, reason)| ExcludedPage {
                    path: page.source.path,
                    reason,
                })
                .collect(),
            errors,
            warnings,
            failed,
            page_problems,
            timings: Timings {
                phases,
                pages: page_times,
            },
            processed_assets,
        }
    }

    /// The variants of every JPEG and PNG a page uses, by URL.
    fn image_variants(
        &self,
        assets: &BTreeMap<String, (Arc<[u8]>, Vec<PathBuf>)>,
    ) -> Vec<(String, Result<ImageSet, String>)> {
        let images = &self.config.images;
        let options = ImageOptions {
            widths: images.widths.clone(),
            avif: images.avif,
            quality: images.quality,
        };
        let cache = self
            .use_cache
            .then(|| self.root.join(crate::cache::CACHE_DIR).join("images"));
        assets
            .par_iter()
            .filter(|(url, _)| {
                url.rsplit_once('.')
                    .is_some_and(|(_, extension)| has_variants(extension))
            })
            .map(|(url, (data, _))| {
                let made = typeset_html::guard::catch(&format!("while resizing `{url}`"), || {
                    typeset_assets::variants(data, &options, cache.as_deref())
                })
                .unwrap_or_else(|crash| Err(format!("{crash}; {}", typeset_html::guard::REPORT)));
                (url.clone(), made)
            })
            .collect()
    }

    /// The `static/` folders, relative to the root: the site's, then its
    /// theme's and those it extends. A file in an earlier one wins.
    pub(crate) fn static_dirs(&self) -> Vec<PathBuf> {
        let mut dirs = vec![PathBuf::from(crate::output::STATIC_DIR)];
        if let Some(theme) = &self.theme {
            dirs.extend(
                theme
                    .dirs()
                    .into_iter()
                    .map(|dir| dir.join(crate::output::STATIC_DIR)),
            );
        }
        dirs
    }

    /// What type errors in scripts are.
    fn type_check(&self) -> typeset_assets::TypeCheck {
        match (self.config.scripts.typecheck, self.dev) {
            (Typecheck::Off, _) => typeset_assets::TypeCheck::Off,
            (Typecheck::Auto, true) => typeset_assets::TypeCheck::Warnings,
            _ => typeset_assets::TypeCheck::Errors,
        }
    }

    /// Processes the theme's and the site's `assets/` folders.
    fn process_assets(&self) -> (typeset_assets::Assets, Vec<Diagnostic>, Vec<Diagnostic>) {
        // The farthest theme first: a later folder's file wins.
        let mut dirs: Vec<PathBuf> = self
            .theme
            .as_ref()
            .map(crate::theme::Theme::dirs)
            .unwrap_or_default()
            .into_iter()
            .rev()
            .map(|dir| dir.join(ASSETS_DIR))
            .collect();
        dirs.push(PathBuf::from(ASSETS_DIR));
        let scripts = &self.config.scripts;
        let mut env = scripts.env.clone();
        env.insert("TYPESET_ENV".into(), self.config.profile.clone().into());
        env.insert("DEV".into(), (self.config.profile == "development").into());
        env.insert(
            "BASE_URL".into(),
            format!("{}/", data::base_path(&self.config)).into(),
        );
        let options = typeset_assets::Options {
            minify: self.config.build.minify,
            scripts_dir: PathBuf::from(crate::cache::SCRIPTS_DIR),
            online: !self.offline,
            scripts_minify: scripts.minify,
            scripts_env: env,
            scripts_theme: data::theme_value(&self.config, self.theme.as_ref()),
            scripts_theme_types: self
                .theme
                .as_ref()
                .map(crate::theme::Theme::typescript_type)
                .unwrap_or_default(),
            scripts_data: self
                .data_files
                .iter()
                .map(|(name, file)| (name.to_owned(), file.value.clone()))
                .collect(),
            scripts_data_types: self.data_files.typescript(),
            scripts_types: crate::content_schema::typescript(&self.collection_defs),
            npm_cache: None,
            type_check: self.type_check(),
            scripts_source_maps: self.dev,
            scripts_integrity: scripts.integrity,
            scripts_cache: self
                .use_cache
                .then(|| Path::new(crate::cache::CACHE_DIR).join("scripts")),
            scripts_runtime: hooks::runtime_command(self.config.hooks.runtime).unwrap_or_default(),
        };
        let (mut assets, errors) = typeset_assets::process(&self.root, &dirs, &options);
        if scripts.integrity {
            let (path, code) = &*crate::islands::RUNTIME;
            assets
                .integrity
                .insert(path.clone(), typeset_assets::integrity(code));
        }
        let diagnostic = |error: typeset_assets::AssetError, warning: bool| {
            let mut diagnostic = if warning {
                Diagnostic::warning(error.message)
            } else {
                Diagnostic::error(error.message)
            };
            match error.position {
                Some((line, column)) => {
                    let text = std::fs::read_to_string(self.root.join(&error.file))
                        .ok()
                        .and_then(|text| text.lines().nth(line as usize - 1).map(str::to_owned));
                    diagnostic.location = Some(SourceLocation {
                        file: error.file,
                        line: line as usize,
                        column: column.max(1) as usize,
                        line_text: text.unwrap_or_default(),
                        length: 1,
                    });
                }
                None => diagnostic.message = format!("{}: {}", error.file, diagnostic.message),
            }
            diagnostic
        };
        let warnings = std::mem::take(&mut assets.warnings)
            .into_iter()
            .map(|warning| diagnostic(warning, true))
            .collect();
        let errors = errors
            .into_iter()
            .map(|error| diagnostic(error, false))
            .collect();
        (assets, errors, warnings)
    }

    /// The theme's folder and those it extends, relative to the root.
    fn theme_dirs(&self) -> Vec<&Path> {
        self.theme
            .as_ref()
            .map(crate::theme::Theme::dirs)
            .unwrap_or_default()
    }

    /// Whether typeset reads the frontmatter field `name` itself.
    fn is_known_field(&self, name: &str) -> bool {
        typeset_typst::frontmatter_kind(name).is_some() || self.config.taxonomies.contains_key(name)
    }

    /// Problems of the frontmatter of `source` with the schema of `def`, each
    /// at its field.
    fn frontmatter_issues(
        &self,
        source: &Source,
        def: &CollectionDef,
        issues: &[Issue],
    ) -> Vec<Diagnostic> {
        if issues.is_empty() {
            return Vec::new();
        }
        let location = |issue: &Issue| self.field_location(source, &issue.path);
        issues
            .iter()
            .map(|issue| {
                let mut problem = Diagnostic::error(format!("frontmatter field {issue}"));
                problem.location = location(issue);
                if problem.location.is_none() {
                    problem.message = format!("{}: {}", slash_path(&source.path), problem.message);
                }
                problem.hints.push(format!(
                    "the fields of these pages are in `{}/{}`",
                    slash_path(&def.dir.path),
                    crate::discover::COLLECTION_FILE
                ));
                problem
            })
            .collect()
    }

    /// Where a frontmatter field of `source` is: in the data the page is made
    /// from, or in the file.
    fn field_location(&self, source: &Source, path: &[String]) -> Option<SourceLocation> {
        let in_item = |field: Option<&[String]>| {
            let item = source.item.as_ref()?;
            let place = item.place(&self.root, &self.data_files, field)?;
            located(
                &self.root,
                &format!("{}: ", crate::from_data::shown(&place)),
            )?
            .location
        };
        let file = slash_path(source.file());
        let text = std::fs::read_to_string(self.root.join(source.file())).unwrap_or_default();
        in_item(Some(path))
            .or_else(|| typeset_typst::frontmatter_location(&file, &text, path))
            .or_else(|| in_item(None))
    }

    /// A problem of the `menu` of `source`, at that field.
    fn menu_problem(&self, source: &Source, message: &str) -> Diagnostic {
        let mut problem = Diagnostic::error(format!("frontmatter field `menu`: {message}"));
        problem.location = self.field_location(source, &["menu".to_owned()]);
        if problem.location.is_none() {
            problem.message = format!("{}: {}", slash_path(&source.path), problem.message);
        }
        problem
    }

    /// The broken references of the pages and the data files.
    fn broken_references(
        &self,
        pages: &[CompiledPage],
        excluded: &[(CompiledPage, Exclusion)],
        failed: &[FailedPage],
        urls: &[(String, PathBuf)],
        index: &SiteIndex,
        collections: &[Collection],
    ) -> Vec<Diagnostic> {
        let schemas: Vec<_> = pages
            .iter()
            .filter_map(|page| {
                let (def, schema) = collections::schema_of(&self.collection_defs, &page.source)?;
                (!schema.schema.targets().is_empty()).then_some((page, def, schema))
            })
            .collect();
        let wanted = schemas
            .iter()
            .map(|(.., schema)| *schema)
            .chain(self.data_files.schemas())
            .flat_map(|schema| schema.schema.targets());
        let left_out: Vec<(String, String, Option<&str>)> = excluded
            .iter()
            .map(|(page, why)| {
                let path = slash_path(&page.source.path);
                (page.url.clone(), path, Some(why.describe()))
            })
            .chain(
                failed
                    .iter()
                    .map(|page| (page.url.clone(), slash_path(&page.source.path), None)),
            )
            .collect();
        let targets = Targets::new(
            wanted,
            urls,
            &index.pages,
            collections,
            &self.data_files,
            &left_out,
        );
        let target = |target: &crate::schema::Target, name: &str| targets.check(target, name);
        let mut problems = Vec::new();
        for (page, def, schema) in schemas {
            let context = Context {
                target: Some(&target),
                ..Context::default()
            };
            // Everything else was checked when the page was compiled.
            let checked = schema.check(
                &page.page.frontmatter,
                &|name| self.is_known_field(name),
                context,
            );
            problems.extend(self.frontmatter_issues(&page.source, def, &checked.errors));
        }
        problems.extend(
            self.data_files
                .check_targets(&self.root, &target)
                .into_iter()
                .map(|message| {
                    located(&self.root, &message).unwrap_or_else(|| Diagnostic::error(message))
                }),
        );
        problems
    }

    fn failed_page(&self, source: &Source, errors: Vec<Diagnostic>) -> FailedPage {
        let text = std::fs::read_to_string(self.root.join(source.file())).unwrap_or_default();
        let field = |name| typeset_typst::frontmatter_string(&text, name);
        let url = |slug: Option<String>| route::url(source, slug.as_deref(), &self.config);
        FailedPage {
            source: source.clone(),
            title: field("title"),
            url: url(field("slug"))
                .or_else(|_| url(None))
                .unwrap_or_default(),
            errors,
        }
    }

    /// Why a page is left out of the site, if it is.
    fn exclusion(&self, meta: &PageMeta) -> Option<Exclusion> {
        let build = &self.config.build;
        if meta.draft && !build.drafts {
            return Some(Exclusion::Draft);
        }
        let future = meta.date.as_ref().is_some_and(|date| self.is_future(date));
        (future && !build.future).then_some(Exclusion::Future)
    }

    /// Whether `date`, that of a page, is after now. One without a time is
    /// published on that day.
    pub fn is_future(&self, date: &str) -> bool {
        if date.contains('T') {
            date > self.now.as_str()
        } else {
            date > &self.now[..10]
        }
    }

    /// Compiles a page, or takes it from the cache. `provisional`: the site
    /// data is not final yet (pass 1).
    fn compile_page(
        &self,
        source: &Source,
        data: &SiteData,
        cache: Option<&Cache>,
        provisional: bool,
    ) -> PageResult {
        let started = Instant::now();
        let mut result = self.compile_page_untimed(source, data, cache, provisional);
        result.time = started.elapsed();
        result
    }

    fn compile_page_untimed(
        &self,
        source: &Source,
        data: &SiteData,
        cache: Option<&Cache>,
        provisional: bool,
    ) -> PageResult {
        let final_data = (!provisional).then_some(data);
        let mut partial = false;
        let (page, warnings, read_index) =
            match cache.and_then(|cache| cache.get(source, final_data)) {
                // A page that read the site data goes to the next pass even from
                // the cache, which checks it against the final data.
                Some(hit) => (hit.page, hit.warnings, hit.read_index),
                None => {
                    let compiled = self.env.compile_page_with(source.file(), data);
                    let page = match compiled.output {
                        Ok(page) => page,
                        // It may need what `page()` does not have yet, such as
                        // its own date: for now only its frontmatter counts.
                        Err(_)
                            if provisional
                                && compiled.read_index
                                && let Some(frontmatter) =
                                    self.env.compile_frontmatter(source.file(), data) =>
                        {
                            partial = true;
                            typeset_typst::Page {
                                body: Vec::new(),
                                assets: Vec::new(),
                                frontmatter,
                                islands: Vec::new(),
                            }
                        }
                        Err(errors) => {
                            return PageResult {
                                page: Err(errors),
                                warnings: compiled.warnings,
                                read_index: compiled.read_index,
                                partial,
                                time: Duration::ZERO,
                            };
                        }
                    };
                    // Pages that depend on the date are compiled every time.
                    if let Some(cache) = cache
                        && !compiled.used_today
                        && !partial
                    {
                        let details = Details {
                            warnings: &compiled.warnings,
                            dependencies: &compiled.dependencies,
                            read_site: compiled.read_site,
                            read_data: compiled.read_index.then_some(data),
                        };
                        cache.put(source, &page, &details);
                    }
                    (page, compiled.warnings, compiled.read_index)
                }
            };
        let mut page = page;
        let mut warnings = warnings;
        // What the item says wins over the template.
        if let Some(item) = &source.item {
            for (name, value) in &item.frontmatter {
                page.frontmatter.insert(name.clone(), value.clone());
            }
        }
        if let Some((def, schema)) = collections::schema_of(&self.collection_defs, source) {
            let themes = self.theme_dirs();
            let images = |image: &str| image_exists(&self.root, &themes, Some(&source.path), image);
            let context = Context {
                image_exists: Some(&images),
                ..Context::default()
            };
            let what = format!("while checking schema of `{}`", slash_path(&source.path));
            let checked = match typeset_html::guard::catch(&what, || {
                schema.check(
                    &page.frontmatter,
                    &|name| self.is_known_field(name),
                    context,
                )
            }) {
                Ok(checked) => checked,
                Err(crash) => {
                    let mut error = Diagnostic::error(crash.to_string());
                    error.hints.push(typeset_html::guard::REPORT.into());
                    return PageResult {
                        page: Err(vec![error]),
                        warnings,
                        read_index,
                        partial,
                        time: Duration::ZERO,
                    };
                }
            };
            let diagnostics = |issues: &[Issue]| self.frontmatter_issues(source, def, issues);
            if !checked.errors.is_empty() {
                return PageResult {
                    page: Err(diagnostics(&checked.errors)),
                    warnings,
                    read_index,
                    partial,
                    time: Duration::ZERO,
                };
            }
            warnings.extend(
                diagnostics(&checked.warnings)
                    .into_iter()
                    .map(|mut problem| {
                        problem.severity = typeset_typst::Severity::Warning;
                        problem
                    }),
            );
            page.frontmatter = checked.value;
        }
        let error = |message: String| PageResult {
            page: Err(vec![Diagnostic::error(format!(
                "{}: {message}",
                slash_path(&source.path)
            ))]),
            warnings: warnings.clone(),
            read_index,
            partial,
            time: Duration::ZERO,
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
        for (taxonomy, names) in &meta.terms {
            if let Some(name) = names
                .iter()
                .find(|name| typeset_html::slug(name).is_empty())
            {
                return error(format!(
                    "the {taxonomy} term `{name}` has no letters or digits to make a URL from"
                ));
            }
        }
        if let Some(canonical) = &meta.canonical
            && let Err(message) = canonical_url(canonical, &self.config)
        {
            return error(message);
        }
        if let Some(image) = &meta.image
            && let Err(message) = seo::image_ref(image, &source.path, &self.config)
        {
            return error(message);
        }
        let url = match route::url(source, meta.slug.as_deref(), &self.config) {
            Ok(url) => url,
            Err(message) => return error(message),
        };
        for alias in &meta.aliases {
            match crate::aliases::normalize(alias) {
                Ok(alias) if alias == url => {
                    return error(format!("the alias `{alias}` is the page's own URL"));
                }
                Ok(_) => {}
                Err(message) => return error(message),
            }
        }
        let words = relations::count_words(&page.body);
        let links = relations::links_of(&page.body, &source.path);
        PageResult {
            page: Ok(CompiledPage {
                source: source.clone(),
                url,
                meta,
                page,
                toc: Vec::new(),
                image: None,
                pdf: None,
                words,
                links,
                reads_site_data: read_index,
            }),
            warnings,
            read_index,
            partial,
            time: Duration::ZERO,
        }
    }
}

/// Problems of pages made from data: those of the template, which every page
/// has, are shown once.
#[derive(Default)]
struct ItemProblems<'a> {
    /// The first page with each problem, its position, and how many more
    /// pages have it.
    seen: HashMap<(String, SourceLocation), usize>,
    first: Vec<(usize, &'a Source, usize)>,
}

impl<'a> ItemProblems<'a> {
    /// Moves the problems of `source` to `all`.
    fn add(&mut self, source: &'a Source, problems: Vec<Diagnostic>, all: &mut Vec<Diagnostic>) {
        if source.item.is_none() {
            return all.extend(problems);
        }
        for problem in problems {
            if let Some(location) = &problem.location {
                let key = (problem.message.clone(), location.clone());
                if let Some(&i) = self.seen.get(&key) {
                    self.first[i].2 += 1;
                    continue;
                }
                self.seen.insert(key, self.first.len());
            }
            self.first.push((all.len(), source, 0));
            all.push(problem);
        }
    }

    /// Says which items the problems in `all` are about.
    fn describe(&self, site: &Site, all: &mut [Diagnostic]) {
        for &(i, source, more) in &self.first {
            let Some(item) = &source.item else { continue };
            let path = slash_path(&source.path);
            let mut hint = match item.place(&site.root, &site.data_files, None) {
                Some(place) => format!(
                    "the page `{path}` is made from {}",
                    crate::from_data::shown(&place)
                ),
                None => format!("on the page `{path}`"),
            };
            if more > 0 {
                hint += &format!("; {more} more pages have the same problem");
            }
            all[i].hints.push(hint);
        }
    }
}

/// What `item()` gives a page.
fn item_of(source: &Source) -> Option<Arc<str>> {
    source.item.as_ref().map(|item| item.value.clone())
}

struct PageResult {
    page: Result<CompiledPage, Vec<Diagnostic>>,
    warnings: Vec<Diagnostic>,
    /// Whether the page used `page()` or `pages()`.
    read_index: bool,
    /// Whether only its frontmatter could be compiled in pass 1.
    partial: bool,
    /// How long compiling took, both passes together.
    time: Duration,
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
            noindex: false,
            weight: 0,
            reading_time: None,
            word_count: None,
            series_order: None,
            menu: Vec::new(),
            translation_key: None,
            translations: Vec::new(),
            authors: config.author.iter().cloned().collect(),
            terms: BTreeMap::new(),
            frontmatter: serde_json::Map::new(),
        }
    }
}

impl SiteIndex {
    /// `complete`: every page is final, also those that read the site data.
    fn new(pages: &[&CompiledPage], config: &Config, complete: bool) -> Self {
        let words = |page: &CompiledPage| (complete || !page.reads_site_data).then_some(page.words);
        let translations = crate::translations::find(pages, config);
        let mut entries: Vec<IndexEntry> = pages
            .iter()
            .zip(translations)
            .map(|(page, translations)| IndexEntry {
                path: slash_path(&page.source.path),
                url: page.url.clone(),
                lang: page.source.lang.clone(),
                title: page.meta.title.clone(),
                date: page.meta.date.clone(),
                updated: page.meta.updated.clone(),
                summary: page.meta.summary.clone(),
                draft: page.meta.draft,
                noindex: page.meta.noindex,
                weight: page.meta.weight,
                reading_time: words(page)
                    .map(|words| config.build.reading_speed.minutes(words, &page.source.lang)),
                word_count: words(page),
                series_order: page.meta.series_order,
                menu: page.meta.menu.clone(),
                translation_key: page.meta.translation_key.clone(),
                translations,
                authors: if page.meta.authors.is_empty() {
                    config.author.iter().cloned().collect()
                } else {
                    page.meta.authors.clone()
                },
                terms: page.meta.terms.clone(),
                frontmatter: page.page.frontmatter.clone(),
            })
            .collect();
        entries.sort_by(|a, b| a.url.cmp(&b.url).then_with(|| a.path.cmp(&b.path)));
        Self { pages: entries }
    }
}

/// The full URL of a frontmatter `canonical`: a site path (`/x/`, under
/// `base_url`) or an absolute http(s) URL.
pub(crate) fn canonical_url(canonical: &str, config: &Config) -> Result<String, String> {
    let wrong = || {
        format!(
            "frontmatter field `canonical` must be a site path starting with `/` or an \
             absolute http(s) URL, not `{canonical}`"
        )
    };
    if let Some(path) = canonical.strip_prefix('/') {
        if path.starts_with('/') {
            return Err(wrong());
        }
        return config
            .base_url
            .join(path)
            .map(String::from)
            .map_err(|_| wrong());
    }
    match url::Url::parse(canonical) {
        Ok(url) if matches!(url.scheme(), "http" | "https") && url.has_host() => Ok(url.into()),
        _ => Err(wrong()),
    }
}

/// A relative path with `/` separators on every system.
pub fn slash_path(path: &Path) -> String {
    let parts: Vec<String> = path
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    parts.join("/")
}

/// A Unix timestamp as `YYYY-MM-DDTHH:MM:SS` in UTC.
pub fn utc_timestamp(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let time = seconds.rem_euclid(86_400);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}",
        time / 3600,
        time % 3600 / 60,
        time % 60
    )
}

#[cfg(test)]
mod tests {
    use super::utc_timestamp;

    #[test]
    fn timestamps() {
        assert_eq!(utc_timestamp(0), "1970-01-01T00:00:00");
        assert_eq!(utc_timestamp(951_782_400), "2000-02-29T00:00:00");
        assert_eq!(utc_timestamp(1_796_084_130), "2026-12-01T00:15:30");
        assert_eq!(utc_timestamp(-1), "1969-12-31T23:59:59");
    }
}
