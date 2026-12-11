//! The whole pipeline: compile, render, plan the output and check its links.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use typeset_typst::Diagnostic;

use crate::output::Output;
use crate::reuse::Reuse;
use crate::search::PendingSearch;
use crate::site::{ExcludedPage, SearchIndex, Site};

/// The result of building a site in memory.
#[derive(Debug)]
pub struct Build {
    /// The output, if it could be planned. Publish it only if there are no
    /// errors.
    pub output: Option<Output>,
    pub errors: Vec<Diagnostic>,
    pub warnings: Vec<Diagnostic>,
    /// Drafts and future pages that were left out.
    pub excluded: Vec<ExcludedPage>,
    /// How many pages came from the page cache.
    pub cached: u64,
    /// External http(s) links → the pages using them, for
    /// [`Site::check_external`].
    pub external_links: BTreeMap<String, Vec<String>>,
    pub timings: Timings,
    /// The search index still to be made, with [`SearchIndex::Later`]: the
    /// output has the last index's files meanwhile.
    pub pending_search: Option<PendingSearch>,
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
    /// Compiles and renders every page, plans the output and checks its
    /// links. Nothing is written.
    pub fn build(&self) -> Build {
        self.build_with(SearchIndex::Now, None)
    }

    /// [`Site::build`], with the search index made as `search` says, and
    /// using what the last build left in `reuse` ([`crate::reuse`]).
    pub fn build_with(&self, search: SearchIndex, reuse: Option<&Reuse>) -> Build {
        let compilation = self.compile();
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
        let mut external = BTreeMap::new();
        let output = match Output::plan(self, &compilation, &rendering) {
            Ok(output) => {
                let checks = output.check(self, &compilation);
                errors.extend(checks.errors);
                warnings.extend(checks.warnings);
                external = checks.external;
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
            external_links: external,
            excluded: compilation.excluded,
            cached: compilation.cached,
            timings,
            pending_search,
        }
    }
}
