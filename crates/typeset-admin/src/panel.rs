//! What the panel knows: the site's files and how its last builds went.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tokio::sync::broadcast;
use typeset_server::{BuildThread, DevServer, Event, HookWindow};
use typeset_site::discover::CONTENT_DIR;
use typeset_site::site::slash_path;
use typeset_site::{Config, Site, SiteOptions};

use crate::access::Access;
use crate::files::SiteFiles;
use crate::overview::{Finding, Overview};
use crate::preferences::Kept;

pub(crate) struct Panel {
    pub(crate) access: Access,
    /// The site's folder.
    pub(crate) root: PathBuf,
    pub(crate) files: SiteFiles,
    pub(crate) preferences: Kept,
    /// Where the site is served.
    pub(crate) site_url: String,
    /// How the site is built to be published, for checking it.
    published: SiteOptions,
    pub(crate) build_thread: BuildThread,
    build: RwLock<Arc<BuildStatus>>,
    /// The files whose change is being built.
    changed: Mutex<Vec<String>>,
    seen: RwLock<Seen>,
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

/// How the last builds went.
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct BuildStatus {
    state: BuildState,
    /// Whether a build went well so far: then that version is served.
    served: bool,
    /// The last builds, the newest first.
    builds: Vec<BuildRecord>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum BuildState {
    /// One is running.
    #[default]
    Building,
    /// The site is served as its files are now.
    Ready,
    /// It has errors; the last good version is served, if there was one.
    Failed,
}

#[derive(Debug, Clone, Serialize)]
struct BuildRecord {
    /// When it ended, in milliseconds since 1970.
    at: u64,
    /// How long it took, in milliseconds.
    ms: u64,
    /// How many pages the site has, with the lists typeset makes, and how
    /// many were made again.
    pages: usize,
    rebuilt: usize,
    /// Some of the files that changed before it, and how many did; none
    /// before the first build.
    changed: Vec<String>,
    changes: usize,
    succeeded: bool,
}

/// How many builds are remembered, and how many changed files of each.
const BUILDS: usize = 12;
const CHANGED: usize = 3;

/// What the last build and the last check found.
#[derive(Debug, Clone, Default)]
pub(crate) struct Seen {
    /// None before the first build ends.
    pub(crate) overview: Option<Arc<Overview>>,
    pub(crate) checked: Option<Checked>,
}

/// A check of the site as it is published: without drafts, with the
/// settings of production.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Checked {
    at: u64,
    ms: u64,
    pages: usize,
    /// What the builds of the panel do not find.
    findings: Vec<Finding>,
}

impl Panel {
    pub(crate) fn new(
        access: Access,
        files: SiteFiles,
        server: &DevServer,
        published: SiteOptions,
    ) -> Self {
        Self {
            access,
            files,
            preferences: Kept::open(server.root()),
            root: server.root().to_owned(),
            site_url: server.url().to_owned(),
            published,
            build_thread: server.build_thread(),
            build: RwLock::default(),
            changed: Mutex::default(),
            seen: RwLock::default(),
            news: broadcast::channel(64).0,
        }
    }

    pub(crate) fn build(&self) -> Arc<BuildStatus> {
        self.build
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(crate) fn seen(&self) -> Seen {
        self.seen
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Takes over what the server reports.
    pub(crate) fn note(&self, event: &Event<'_>) {
        match event {
            Event::Changed(paths) => {
                let paths: Vec<String> = paths.iter().map(|path| slash_path(path)).collect();
                let _ = self.news.send(News::Changed(paths.as_slice().into()));
                *self.changed.lock().unwrap_or_else(PoisonError::into_inner) = paths;
                self.set(BuildStatus {
                    state: BuildState::Building,
                    ..(*self.build()).clone()
                });
            }
            Event::Built {
                site,
                build,
                rendered,
                reused,
                changed,
                elapsed,
                served,
            } => {
                let mut overview = Overview::new(site, build);
                if let Ok(config) = Config::load(&self.root, &self.published.config) {
                    overview.base_url = config.base_url.to_string();
                }
                self.look(overview, changed);
                self.ended(
                    millis(*elapsed),
                    *rendered,
                    rendered.saturating_sub(*reused),
                    *served,
                );
            }
            Event::LoadFailed(errors) => {
                let before = self.seen().overview;
                self.look(Overview::broken(before.as_deref(), errors), &[]);
                self.ended(0, 0, 0, false);
            }
            Event::Listening(_) | Event::SearchFailed(_) => {}
        }
    }

    /// Shows `overview` from now on. What the last check found about a file
    /// that `changed` since is gone.
    fn look(&self, overview: Overview, changed: &[PathBuf]) {
        let changed: Vec<String> = changed.iter().map(|path| slash_path(path)).collect();
        let mut seen = self.seen.write().unwrap_or_else(PoisonError::into_inner);
        if changed.iter().any(|path| !path.starts_with(CONTENT_DIR)) {
            // A template or a setting: it may be about every page.
            seen.checked = None;
        }
        if let Some(checked) = &mut seen.checked {
            checked.findings.retain(|finding| {
                let mut files = overview.files_of(finding);
                !files.any(|file| changed.iter().any(|it| it == file))
            });
        }
        seen.overview = Some(Arc::new(overview));
    }

    /// A build ended, after `ms` milliseconds.
    fn ended(&self, ms: u64, pages: usize, rebuilt: usize, succeeded: bool) {
        let mut changed =
            std::mem::take(&mut *self.changed.lock().unwrap_or_else(PoisonError::into_inner));
        let changes = changed.len();
        changed.truncate(CHANGED);
        let record = BuildRecord {
            at: now(),
            ms,
            pages,
            rebuilt,
            changed,
            changes,
            succeeded,
        };
        let before = self.build();
        let mut builds = before.builds.clone();
        builds.insert(0, record);
        builds.truncate(BUILDS);
        let state = if succeeded {
            BuildState::Ready
        } else {
            BuildState::Failed
        };
        self.set(BuildStatus {
            state,
            served: before.served || succeeded,
            builds,
        });
    }

    fn set(&self, build: BuildStatus) {
        let build = Arc::new(build);
        *self.build.write().unwrap_or_else(PoisonError::into_inner) = build.clone();
        let _ = self.news.send(News::Build(build));
    }

    /// Builds the site as it is published, without writing it, and keeps
    /// what only that finds. On the build thread; returns when the hooks ran.
    pub(crate) fn check(&self) -> Vec<HookWindow> {
        let started = Instant::now();
        let found = typeset_typst::catch_panic("while checking the site", || {
            let site = Site::load(&self.root, &self.published)
                .map_err(|err| err.diagnostics(&self.root))?;
            let mut build = site.build();
            let windows = std::mem::take(&mut build.hook_windows);
            Ok((Overview::new(&site, &build), windows))
        })
        .unwrap_or_else(|crash| Err(vec![*crash]));
        let (overview, windows) =
            found.unwrap_or_else(|errors| (Overview::broken(None, &errors), Vec::new()));
        let mut seen = self.seen.write().unwrap_or_else(PoisonError::into_inner);
        let known = seen.overview.clone().unwrap_or_default();
        seen.checked = Some(Checked {
            at: now(),
            ms: millis(started.elapsed()),
            pages: overview.pages.len(),
            findings: overview
                .findings
                .into_iter()
                .filter(|finding| !known.findings.iter().any(|it| it.is_same(finding)))
                .collect(),
        });
        windows
    }
}

fn millis(time: Duration) -> u64 {
    time.as_millis().try_into().unwrap_or(u64::MAX)
}

fn now() -> u64 {
    millis(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default(),
    )
}

/// Now in seconds, for the date of a new page.
pub(crate) fn seconds() -> i64 {
    (now() / 1000).try_into().unwrap_or(i64::MAX)
}
