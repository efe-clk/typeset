//! What the panel knows: the site's files and how its last build went.

use std::path::PathBuf;
use std::sync::{Arc, PoisonError, RwLock};

use serde::Serialize;
use tokio::sync::broadcast;
use typeset_server::Event;
use typeset_site::site::slash_path;
use typeset_typst::Diagnostic;

use crate::access::Access;
use crate::files::SiteFiles;

pub(crate) struct Panel {
    pub(crate) access: Access,
    pub(crate) files: SiteFiles,
    /// Where the site is served.
    pub(crate) site_url: String,
    build: RwLock<Arc<BuildStatus>>,
    pub(crate) news: broadcast::Sender<News>,
}

/// What open panels are told as it happens.
#[derive(Debug, Clone)]
pub(crate) enum News {
    /// A build started or ended.
    Build(Arc<BuildStatus>),
    /// These files changed, by whoever it was: the panel itself, another
    /// editor, git.
    Changed(Arc<[String]>),
}

/// How the last build went.
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct BuildStatus {
    pub(crate) state: BuildState,
    /// How long it took.
    pub(crate) elapsed_ms: u64,
    /// How many pages the site has.
    pub(crate) pages: usize,
    pub(crate) errors: Vec<Diagnostic>,
    pub(crate) warnings: Vec<Diagnostic>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum BuildState {
    /// Running: the rest is that of the build before.
    #[default]
    Building,
    /// The site is served as its files are now.
    Ready,
    /// It has errors; the last good version is served, if there was one.
    Failed,
}

impl Panel {
    pub(crate) fn new(access: Access, files: SiteFiles, site_url: &str) -> Self {
        Self {
            access,
            files,
            site_url: site_url.to_owned(),
            build: RwLock::default(),
            news: broadcast::channel(64).0,
        }
    }

    pub(crate) fn build(&self) -> Arc<BuildStatus> {
        self.build
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Takes over what the server reports.
    pub(crate) fn note(&self, event: &Event<'_>) {
        match event {
            Event::Changed(paths) => {
                let paths = paths.iter().map(|path: &PathBuf| slash_path(path));
                let _ = self.news.send(News::Changed(paths.collect()));
                self.set(BuildStatus {
                    state: BuildState::Building,
                    ..(*self.build()).clone()
                });
            }
            Event::Built {
                build,
                elapsed,
                served,
                ..
            } => self.set(BuildStatus {
                state: if *served {
                    BuildState::Ready
                } else {
                    BuildState::Failed
                },
                elapsed_ms: elapsed.as_millis().try_into().unwrap_or(u64::MAX),
                pages: build.timings.pages.len(),
                errors: build.errors.clone(),
                warnings: build.warnings.clone(),
            }),
            Event::LoadFailed(errors) => self.set(BuildStatus {
                state: BuildState::Failed,
                errors: errors.to_vec(),
                ..BuildStatus::default()
            }),
            Event::Listening(_) | Event::SearchFailed(_) => {}
        }
    }

    fn set(&self, build: BuildStatus) {
        let build = Arc::new(build);
        *self.build.write().unwrap_or_else(PoisonError::into_inner) = build.clone();
        let _ = self.news.send(News::Build(build));
    }
}
