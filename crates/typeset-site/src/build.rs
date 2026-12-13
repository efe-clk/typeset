//! The whole pipeline: compile, render, plan the output and check its links.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use typeset_typst::{Diagnostic, Severity};

use crate::collections::Collection;
use crate::hooks;
use crate::output::Output;
use crate::problems::{FailedPage, PageProblem};
use crate::reuse::Reuse;
use crate::search::PendingSearch;
use crate::site::{ExcludedPage, SearchIndex, Site, SiteIndex};
use crate::weights::{self, PageWeight};

/// The result of building a site in memory.
#[derive(Debug)]
pub struct Build {
    /// The output, if it could be planned. Publish it only if there are no
    /// errors.
    pub output: Option<Output>,
    pub errors: Vec<Diagnostic>,
    pub warnings: Vec<Diagnostic>,
    /// The pages that did not compile; their errors are also in `errors`.
    pub failed: Vec<FailedPage>,
    /// The errors and warnings about finished pages, for programs to act on.
    pub page_problems: Vec<PageProblem>,
    /// The pages that compiled.
    pub index: SiteIndex,
    /// Collections per language; their pages are positions in `index.pages`.
    pub collections: Vec<Collection>,
    /// Drafts and future pages that were left out.
    pub excluded: Vec<ExcludedPage>,
    /// How many pages came from the page cache.
    pub cached: u64,
    /// External http(s) links → the pages using them, for
    /// [`Site::check_external`].
    pub external_links: BTreeMap<String, Vec<String>>,
    /// What the compiled scripts import, for [`Site::script_weights`].
    pub script_parts: weights::Parts,
    pub timings: Timings,
    /// The search index still to be made, with [`SearchIndex::Later`]: the
    /// output has the last index's files meanwhile.
    pub pending_search: Option<PendingSearch>,
    /// When build hooks ran: `(stage, start, end, wall_end)`. `typeset dev`
    /// ignores the changes hooks made to the site so they do not start the
    /// next build.
    pub hook_windows: Vec<(hooks::Stage, Instant, Instant, SystemTime)>,
    /// The build hooks that ran, in order.
    pub hook_runs: Vec<hooks::Run>,
}

/// How long a build took, for `--timings`.
#[derive(Debug, Clone, Default)]
pub struct Timings {
    /// Each phase, in order.
    pub phases: Vec<(&'static str, Duration)>,
    /// Each page's compile time (both passes together), slowest first.
    pub pages: Vec<(PathBuf, Duration)>,
}

impl Build {
    /// Whether the build has no errors.
    pub fn succeeded(&self) -> bool {
        self.errors.is_empty() && self.output.is_some()
    }
}

impl Site {
    /// How much JavaScript each page of `build` loads, the heaviest first.
    pub fn script_weights(&self, build: &Build) -> Vec<PageWeight> {
        build.output.as_ref().map_or_else(Vec::new, |output| {
            weights::pages(
                output,
                crate::data::base_path(&self.config),
                &build.script_parts,
            )
        })
    }

    /// Compiles and renders every page, plans the output and checks its
    /// links. Nothing is written.
    pub fn build(&self) -> Build {
        self.build_with(SearchIndex::Now, None)
    }

    /// [`Site::build`], with the search index made as `search` says, and
    /// using what the last build left in `reuse` ([`crate::reuse`]).
    pub fn build_with(&self, search: SearchIndex, reuse: Option<&Reuse>) -> Build {
        let mut hook_windows: Vec<(hooks::Stage, Instant, Instant, SystemTime)> = self
            .pre_build
            .window
            .zip(self.pre_build.end_time)
            .map(|((start, end), end_time)| (hooks::Stage::PreBuild, start, end, end_time))
            .into_iter()
            .collect();
        if !self.pre_build.errors.is_empty() {
            // The site may lack what the hook was to make: nothing is built.
            return Build {
                output: None,
                errors: self.pre_build.errors.clone(),
                warnings: self.pre_build.warnings.clone(),
                failed: Vec::new(),
                page_problems: Vec::new(),
                index: SiteIndex::default(),
                collections: Vec::new(),
                excluded: Vec::new(),
                cached: 0,
                external_links: BTreeMap::new(),
                script_parts: weights::Parts::new(),
                timings: Timings::default(),
                pending_search: None,
                hook_windows,
                hook_runs: self.pre_build.runs.clone(),
            };
        }
        let mut hook_runs = self.pre_build.runs.clone();
        let mut compilation = self.compile();
        let mut page_problems = std::mem::take(&mut compilation.page_problems);
        let mut timings = compilation.timings.clone();
        let started = Instant::now();
        let mut rendering = self.render_with(&compilation, search, reuse);
        let pending_search = rendering.pending_search.take();
        let search = rendering.search_time;
        timings
            .phases
            .push(("templates", started.elapsed().saturating_sub(search)));
        if self.config.build.search {
            timings.phases.push(("search index", search));
        }
        let started = Instant::now();
        let mut errors = compilation.errors.clone();
        errors.extend(rendering.errors.iter().cloned());
        let mut warnings = compilation.warnings.clone();
        warnings.extend(rendering.warnings.iter().cloned());
        warnings.extend(self.pre_build.warnings.iter().cloned());
        warnings.extend(
            self.templates
                .warnings()
                .iter()
                .map(|message| Diagnostic::warning(message.clone())),
        );
        warnings.extend(
            self.theme
                .as_ref()
                .map(crate::theme::Theme::compatibility_warnings)
                .unwrap_or_default()
                .into_iter()
                .map(Diagnostic::warning),
        );
        let lock = crate::lock::check(&self.root);
        errors.extend(lock.errors.into_iter().map(Diagnostic::error));
        warnings.extend(lock.warnings.into_iter().map(Diagnostic::warning));
        warnings.extend(
            self.theme_warnings
                .iter()
                .map(|message| Diagnostic::warning(message.clone())),
        );
        let in_files = self.data_files.warnings.iter().chain(&self.item_warnings);
        warnings.extend(in_files.map(|message| {
            let mut warning = crate::site::located(&self.root, message)
                .unwrap_or_else(|| Diagnostic::error(message.clone()));
            warning.severity = Severity::Warning;
            warning
        }));
        let mut external = BTreeMap::new();
        let base = crate::data::base_path(&self.config);
        let script_parts = weights::parts(&compilation.processed_assets);
        let output = match Output::plan(self, &compilation, &rendering) {
            Ok(mut output) => {
                // What the hooks write joins the output before the links are
                // checked: pages may link to it, and its pages are checked.
                errors.extend(hooks::add_files(
                    &mut output,
                    &self.pre_build,
                    hooks::Stage::PreBuild,
                ));
                if self.hooks && errors.is_empty() {
                    let started = Instant::now();
                    let context = hooks::Context {
                        root: &self.root,
                        config: &self.config,
                        dev: self.dev,
                        offline: self.offline,
                        changed: self.changed.as_deref(),
                    };
                    let ran = hooks::run(hooks::Stage::PostBuild, &context, Some(&output));
                    if let Some(((start, end), end_time)) = ran.window.zip(ran.end_time) {
                        hook_windows.push((hooks::Stage::PostBuild, start, end, end_time));
                    }
                    errors.extend(ran.errors.iter().cloned());
                    warnings.extend(ran.warnings.iter().cloned());
                    hook_runs.extend(ran.runs.iter().cloned());
                    errors.extend(hooks::add_files(&mut output, &ran, hooks::Stage::PostBuild));
                    if ran.window.is_some() {
                        timings.phases.push(("post_build hooks", started.elapsed()));
                    }
                }
                let checks = output.check(self, &compilation);
                for found in &checks.problems {
                    let to = match found.diagnostic.severity {
                        Severity::Error => &mut errors,
                        Severity::Warning => &mut warnings,
                    };
                    to.push(found.diagnostic.clone());
                }
                page_problems.extend(checks.problems);
                external = checks.external;
                // `typeset dev` does not minify: its sizes say nothing.
                if let Some(budget) = self.config.scripts.budget_kb
                    && !self.dev
                {
                    let pages = weights::pages(&output, base, &script_parts);
                    warnings.extend(weights::over_budget(&pages, budget));
                }
                Some(output)
            }
            Err(problems) => {
                errors.extend(problems);
                None
            }
        };
        timings
            .phases
            .push(("output plan and link check", started.elapsed()));
        Build {
            output,
            errors,
            warnings,
            failed: compilation.failed,
            page_problems,
            index: compilation.index,
            collections: compilation.collections,
            external_links: external,
            script_parts,
            excluded: compilation.excluded,
            cached: compilation.cached,
            timings,
            pending_search,
            hook_windows,
            hook_runs,
        }
    }
}
