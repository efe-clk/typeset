//! The whole pipeline: compile, render, plan the output and check its links.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use tfw_typst::Diagnostic;

use crate::output::Output;
use crate::site::{ExcludedPage, Site};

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
    pub timings: Timings,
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
        let compilation = self.compile();
        let mut timings = compilation.timings.clone();
        let started = Instant::now();
        let rendering = self.render(&compilation);
        timings.phases.push(("templates", started.elapsed()));
        let started = Instant::now();
        let mut errors = compilation.errors.clone();
        errors.extend(rendering.errors.iter().cloned());
        let output = match Output::plan(self, &compilation, &rendering) {
            Ok(output) => {
                errors.extend(output.check_links(self));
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
            warnings: compilation.warnings,
            excluded: compilation.excluded,
            cached: compilation.cached,
            timings,
        }
    }
}
