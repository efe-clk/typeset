//! Development server: `typeset dev`; and `typeset preview` ([`preview`]).
//!
//! - The site is built in memory and served from there; nothing is written.
//! - The server listens first, so the site is built with its address as
//!   `base_url` and every link works locally.
//! - A file watcher rebuilds the site when the project changes (changes
//!   within 100 ms are taken together). If the build succeeds, it replaces
//!   the served site and browsers reload; if not, the last good site stays.
//! - HTML pages get a small script that listens to `/__typeset/events`
//!   (Server-Sent Events) and reloads the page. It exists only here, never in
//!   `typeset build`.
//! - When only stylesheets changed (the changed files are `.css`, or
//!   `site.toml` and `theme.toml` with a theme's settings, and the output
//!   differs only in CSS files and the `<link>` tags of pages that load
//!   them), browsers are told `css` instead: the script swaps the
//!   stylesheets without reloading, so the page keeps its scroll position.
//! - The search index is not waited for: a rebuild is served with the last
//!   index, and the new one replaces it once Pagefind is done
//!   ([`typeset_site::site::SearchIndex::Later`]). Searching meanwhile finds
//!   the pages as they were.
//!
//! Tokio lives only in this crate; building stays synchronous, on its own
//! thread.

use std::collections::HashMap;
use std::convert::Infallible;
use std::ffi::OsStr;
use std::net::{SocketAddr, TcpListener};
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant, SystemTime};

use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, Uri, header};
use axum::response::sse::{Event as SseEvent, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use notify_debouncer_full::notify::{EventKind, RecommendedWatcher, RecursiveMode};
use notify_debouncer_full::{DebounceEventResult, Debouncer, RecommendedCache, new_debouncer};
use percent_encoding::percent_decode_str;
use tokio::sync::broadcast;
use tokio_stream::StreamExt;
use tokio_stream::wrappers::BroadcastStream;
use typeset_site::build::Build;
use typeset_site::config::{CONFIG_FILE, Override};
use typeset_site::npm::MODULES;
use typeset_site::output::{DEFAULT_OUT_DIR, OutputFile};
use typeset_site::reuse::Reuse;
use typeset_site::search::{PendingSearch, is_search_file};
use typeset_site::site::{ASSETS_DIR, SearchIndex, SiteAsset};
use typeset_site::templates::THEMES_DIR;
use typeset_site::theme::THEME_FILE;
use typeset_site::{Site, SiteOptions};

mod preview;

pub use preview::{PreviewOptions, preview};

/// The path of the live reload events.
const EVENTS_PATH: &str = "/__typeset/events";

/// The client side of live reload and the error panel.
const LIVE_SCRIPT: &str = include_str!("client/live.js");

/// How to run the server.
pub struct DevOptions {
    /// The site folder.
    pub root: PathBuf,
    /// How to load the site; `base_url` is replaced by the server's address.
    pub site: SiteOptions,
    /// Where to listen; port 0 picks a free port.
    pub address: SocketAddr,
}

/// Another app to serve (the admin panel), at an address of its own.
pub struct Companion {
    pub listener: TcpListener,
    pub app: Router,
}

/// What the names of files start with that are being written and then renamed
/// (by the admin panel): not changes of the site.
pub const TEMPORARY_PREFIX: &str = ".typeset-";

/// What happens, for the command line to show.
pub enum Event<'a> {
    /// The server listens at this URL.
    Listening(&'a str),
    /// These files changed (relative to the site); a build of them starts.
    Changed(&'a [PathBuf]),
    /// The site was built after `changed` files changed (none for the
    /// first build); `served` says whether it is now being served.
    Built {
        site: &'a Site,
        build: &'a Build,
        /// How many pages the site has, with the lists typeset makes, and
        /// how many of them were not rendered again.
        rendered: usize,
        reused: usize,
        changed: &'a [PathBuf],
        elapsed: Duration,
        served: bool,
    },
    /// The site could not be loaded (`site.toml`, templates, ...), or its
    /// build crashed.
    LoadFailed(&'a [typeset_typst::Diagnostic]),
    /// The search index of the served site could not be made.
    SearchFailed(&'a str),
}

/// When a build hook ran.
pub type HookWindow = (typeset_site::hooks::Stage, Instant, Instant, SystemTime);

/// What the build thread is given to do.
enum Work {
    /// These paths changed, and when.
    Changes(Vec<(PathBuf, Instant)>),
    /// Something to do between two builds.
    Job(Job),
}

type Job = Box<dyn FnOnce() -> Vec<HookWindow> + Send>;

/// The thread that builds the site, for other work that must not run during
/// a build: another build of the site, whose hooks write the same files.
#[derive(Clone)]
pub struct BuildThread(mpsc::Sender<Work>);

impl BuildThread {
    /// Runs `job` after the current build. It returns when build hooks ran:
    /// what they wrote into the site starts no build.
    pub fn run(&self, job: impl FnOnce() -> Vec<HookWindow> + Send + 'static) {
        // The thread ends with the program.
        let _ = self.0.send(Work::Job(Box::new(job)));
    }
}

/// Shows events to the user.
pub type Reporter = Arc<dyn Fn(Event<'_>) + Send + Sync>;

/// The files being served, by path without the leading `/`.
type Files = HashMap<String, OutputFile>;

#[derive(Clone)]
struct AppState {
    files: Arc<RwLock<Option<Arc<Files>>>>,
    /// The errors of the last build as JSON, if it failed. Browsers that
    /// connect later get them first.
    errors: Arc<RwLock<Option<Arc<str>>>>,
    messages: broadcast::Sender<Message>,
    /// What each build leaves for the next one.
    reuse: Arc<Reuse>,
}

/// What browsers are told.
#[derive(Clone)]
enum Message {
    /// A build succeeded: reload.
    Reload,
    /// A build succeeded and only stylesheets changed: load them again.
    Styles,
    /// A build succeeded and only scripts of islands (and stylesheets)
    /// changed: replace those islands.
    Islands,
    /// A build failed: show these errors (JSON).
    Errors(Arc<str>),
}

/// The server, listening but not yet serving.
pub struct DevServer {
    root: PathBuf,
    site: SiteOptions,
    listener: TcpListener,
    url: String,
    work: (mpsc::Sender<Work>, mpsc::Receiver<Work>),
}

impl DevServer {
    /// Listens at the address, which decides the site's URL.
    pub fn bind(options: DevOptions) -> Result<Self, String> {
        // The watcher reports absolute paths, so compare with an absolute root.
        let root = std::fs::canonicalize(&options.root)
            .map_err(|err| format!("cannot open `{}`: {err}", options.root.display()))?;
        let listener = TcpListener::bind(options.address)
            .map_err(|err| format!("cannot listen at {}: {err}", options.address))?;
        let address = listener
            .local_addr()
            .map_err(|err| format!("cannot read the server address: {err}"))?;
        let url = format!("http://{address}/");
        let mut site = options.site;
        site.config
            .overrides
            .push(Override::new("typeset dev", "base_url", url.as_str()));
        Ok(Self {
            root,
            site,
            listener,
            url,
            work: mpsc::channel(),
        })
    }

    /// The thread the site is built on.
    pub fn build_thread(&self) -> BuildThread {
        BuildThread(self.work.0.clone())
    }

    /// The site's folder, as an absolute path.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Where the site is served: `http://127.0.0.1:1111/`.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Builds the site, serves it and builds it again whenever it changes,
    /// until Ctrl+C. The `companion` is served from the start, before the
    /// first build is done.
    pub fn run(self, companion: Option<Companion>, report: Reporter) -> Result<(), String> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|err| format!("cannot start the server: {err}"))?;
        let companion = companion.map(|it| runtime.spawn(listen(it.listener, it.app)));
        let state = AppState {
            files: Arc::new(RwLock::new(None)),
            errors: Arc::new(RwLock::new(None)),
            messages: broadcast::channel(16).0,
            reuse: Arc::new(Reuse::default()),
        };
        let root = self.root;
        let options = self.site;

        // Watching starts before the first build: a change made while that
        // runs is built next.
        let (changes, work) = self.work;
        let watcher = watch(&root, changes)?;
        let hook_windows = rebuild(&root, &options, &state, &report, &[]);
        {
            let state = state.clone();
            let report = report.clone();
            std::thread::spawn(move || {
                follow(&root, watcher, &work, hook_windows, |changed| {
                    report(Event::Changed(changed));
                    rebuild(&root, &options, &state, &report, changed)
                });
            });
        }

        runtime.block_on(async move {
            let app = Router::new()
                .route(EVENTS_PATH, get(events))
                .fallback(get(file))
                .with_state(state);
            report(Event::Listening(&self.url));
            let companion = async {
                match companion {
                    Some(task) => task.await.unwrap_or_else(|err| Err(err.to_string())),
                    None => std::future::pending().await,
                }
            };
            // Not a graceful shutdown: an open page keeps its connection to
            // the events, so that would wait for the browser.
            tokio::select! {
                stopped = listen(self.listener, app) => stopped,
                stopped = companion => stopped,
                _ = tokio::signal::ctrl_c() => Ok(()),
            }
        })
    }
}

type Watcher = Debouncer<RecommendedWatcher, RecommendedCache>;

/// Starts watching the sources of the site at `root`; what changes is sent
/// to `changes`.
fn watch(root: &Path, changes: mpsc::Sender<Work>) -> Result<Watcher, String> {
    let site = root.to_owned();
    let mut debouncer = new_debouncer(
        Duration::from_millis(100),
        None,
        move |result: DebounceEventResult| {
            let Ok(events) = result else { return };
            let paths: Vec<(PathBuf, Instant)> = events
                .iter()
                .filter(|event| {
                    matches!(
                        event.kind,
                        EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)
                    )
                })
                .flat_map(|event| event.paths.iter().map(|path| (path, event.time)))
                .filter(|(path, _)| is_source(&site, path))
                .map(|(path, time)| (path.clone(), time))
                .collect();
            if !paths.is_empty() {
                let _ = changes.send(Work::Changes(paths));
            }
        },
    )
    .map_err(|err| format!("cannot watch the site folder: {err}"))?;
    // Watch the root non-recursively and each source folder recursively, so
    // `.typeset/`, `dist/`, `.git/`, `node_modules/` and `target/` never add
    // OS watches or flood the watcher with build-artifact events.
    debouncer
        .watch(root, RecursiveMode::NonRecursive)
        .map_err(|err| format!("cannot watch `{}`: {err}", root.display()))?;
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() && is_source(root, &path) {
                let _ = debouncer.watch(&path, RecursiveMode::Recursive);
            }
        }
    }
    Ok(debouncer)
}

/// Calls `rebuild` with the files that changed (relative to the site) each
/// time some did, and runs the jobs between; both return when the build hooks
/// ran.
fn follow(
    root: &Path,
    mut watcher: Watcher,
    work: &mpsc::Receiver<Work>,
    mut hook_windows: Vec<HookWindow>,
    rebuild: impl Fn(&[PathBuf]) -> Vec<HookWindow>,
) {
    while let Ok(first) = work.recv() {
        // Take everything that arrived meanwhile.
        let (mut events, mut jobs) = (Vec::new(), Vec::new());
        for work in std::iter::once(first).chain(work.try_iter()) {
            match work {
                Work::Changes(more) => events.extend(more),
                Work::Job(job) => jobs.push(job),
            }
        }
        // Watch newly created top-level source directories too.
        for (path, _) in &events {
            if path.parent() == Some(root) && path.is_dir() && is_source(root, path) {
                let _ = watcher.watch(path, RecursiveMode::Recursive);
            }
        }
        // Files the build hooks wrote into the site must not start another
        // build, or a hook writing into `content/` would rebuild forever.
        let mut changed: Vec<PathBuf> = events
            .into_iter()
            .filter(|(path, time)| !during_hooks(root, path, *time, &hook_windows))
            .map(|(path, _)| match path.strip_prefix(root) {
                // Show paths relative to the site.
                Ok(relative) => relative.to_owned(),
                Err(_) => path,
            })
            .collect();
        if !changed.is_empty() {
            changed.sort();
            changed.dedup();
            hook_windows = rebuild(&changed);
        }
        for job in jobs {
            hook_windows.extend(job());
        }
    }
}

/// Serves `app` at `listener`.
async fn listen(listener: TcpListener, app: Router) -> Result<(), String> {
    let served = async {
        listener.set_nonblocking(true)?;
        axum::serve(tokio::net::TcpListener::from_std(listener)?, app).await
    };
    served
        .await
        .map_err(|err: std::io::Error| format!("the server stopped: {err}"))
}

/// Whether a changed path can affect the site: not the output, typeset's cache,
/// npm packages (`package-lock.json` changes with them), version control or
/// other hidden folders.
fn is_source(root: &Path, path: &Path) -> bool {
    let Ok(relative) = path.strip_prefix(root) else {
        return false;
    };
    let mut components = relative.components();
    let Some(Component::Normal(first)) = components.next() else {
        return false;
    };
    let hidden = |name: &OsStr| name.to_string_lossy().starts_with('.');
    // A theme may be a repository of its own: `themes/docs/.git/`.
    if first == THEMES_DIR
        && let Some(Component::Normal(inner)) = components.nth(1)
        && hidden(inner)
    {
        return false;
    }
    !hidden(first)
        && ![DEFAULT_OUT_DIR, "target", MODULES]
            .iter()
            .any(|made| first == *made)
        && !path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with(TEMPORARY_PREFIX))
}

/// How long after a build hook ends its file changes may still arrive from
/// the OS watcher (`event.time` is stamped before debouncing, so this only
/// covers kernel delivery delay, not the debounce window).
const HOOK_MARGIN: Duration = Duration::from_millis(50);

/// Whether `path` is a site source input that a `post_build` hook is not
/// expected to write; edits to these during `post_build` were not in the
/// build and must trigger a rebuild.
fn is_site_input(root: &Path, path: &Path) -> bool {
    let Ok(relative) = path.strip_prefix(root) else {
        return false;
    };
    let Some(Component::Normal(first)) = relative.components().next() else {
        return false;
    };
    matches!(
        first.to_str(),
        Some(
            "content"
                | "data"
                | "templates"
                | "assets"
                | "i18n"
                | "static"
                | "themes"
                | "site.toml"
        )
    )
}

/// Whether a file change seen at `time` came while a build hook ran.
fn during_hooks(root: &Path, path: &Path, time: Instant, windows: &[HookWindow]) -> bool {
    let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    windows.iter().any(|&(stage, start, end, end_time)| {
        if !(start <= time && time <= end + HOOK_MARGIN) {
            return false;
        }
        if stage == typeset_site::hooks::Stage::PostBuild && is_site_input(root, path) {
            return false;
        }
        // If the file on disk was modified after the hook finished, keep it.
        !modified.is_some_and(|mtime| mtime > end_time)
    })
}

/// Loads and builds the site; serves the result if it has no errors.
/// Returns when the build hooks ran.
fn rebuild(
    root: &Path,
    options: &SiteOptions,
    state: &AppState,
    report: &Reporter,
    changed: &[PathBuf],
) -> Vec<HookWindow> {
    let started = Instant::now();
    let mut options = options.clone();
    // The first build has no changed files: the hooks see everything as new.
    options.changed = (!changed.is_empty()).then(|| changed.to_vec());
    let site = match Site::load(root, &options) {
        Ok(site) => site,
        Err(err) => {
            let errors = err.diagnostics(root);
            fail(state, &errors);
            report(Event::LoadFailed(&errors));
            return Vec::new();
        }
    };
    // A crash outside the guarded Typst calls must not end the rebuild
    // thread: `typeset dev` would keep serving but stop rebuilding.
    let previous = search_files(state);
    let build = typeset_typst::catch_panic("while building the site", || {
        site.build_with(SearchIndex::Later(previous), Some(&state.reuse))
    });
    let mut build = match build {
        Ok(build) => build,
        Err(error) => {
            let errors = [*error];
            fail(state, &errors);
            report(Event::LoadFailed(&errors));
            return Vec::new();
        }
    };
    let served = build.succeeded();
    if served && let Some(output) = &build.output {
        let files: Files = output
            .files
            .iter()
            .map(|(path, file)| (path.clone(), file.clone()))
            .collect();
        let files = Arc::new(files);
        let had_errors = state.errors.read().expect("not poisoned").is_some();
        let last = state
            .files
            .write()
            .expect("not poisoned")
            .replace(files.clone());
        *state.errors.write().expect("not poisoned") = None;
        let css_changed = !changed.is_empty() && changed.iter().all(|path| may_be_style(path));
        // After errors, reloading also takes their panel away.
        let message = match last {
            Some(last) if css_changed && !had_errors && styles_only(&last, &files) => {
                Message::Styles
            }
            Some(last)
                if !changed.is_empty()
                    && changed.iter().all(|path| is_asset(path))
                    && !had_errors
                    && islands_only(&last, &files) =>
            {
                Message::Islands
            }
            _ => Message::Reload,
        };
        let _ = state.messages.send(message);
        if let Some(pending) = build.pending_search.take() {
            index_later(pending, files, state.clone(), report.clone());
        }
    } else {
        fail(state, &build.errors);
    }
    report(Event::Built {
        site: &site,
        build: &build,
        rendered: state.reuse.rendered(),
        reused: state.reuse.reused(),
        changed,
        elapsed: started.elapsed(),
        served,
    });
    // Keep the memory of Typst's caches in check between builds.
    comemo::evict(10);
    std::mem::take(&mut build.hook_windows)
}

/// Whether a changed file (relative to the site) may change nothing but
/// stylesheets: one itself, or where a theme's settings are (`css =
/// "--accent"`). What it did change is up to [`styles_only`].
fn may_be_style(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "css")
        || path == Path::new(CONFIG_FILE)
        || (path.starts_with(THEMES_DIR) && path.ends_with(THEME_FILE))
}

/// Whether `new` differs from `old` only in stylesheets: CSS files, and in
/// pages only the `<link>` tags that load them. The search files, which
/// follow later, are left out.
fn styles_only(old: &Files, new: &Files) -> bool {
    same_but(old, new, &|path| path.ends_with(".css"), &|html| {
        without_links(html, &[".css"])
    })
}

/// Whether a changed file (relative to the site) is in a folder of assets.
fn is_asset(path: &Path) -> bool {
    let mut parts = path.iter();
    match parts.next() {
        Some(first) if first == ASSETS_DIR => true,
        Some(first) if first == THEMES_DIR => parts.nth(1).is_some_and(|part| part == ASSETS_DIR),
        _ => false,
    }
}

/// Whether `new` differs from `old` only in compiled scripts and
/// stylesheets, and in pages only in the names of the islands' scripts. A
/// changed script of the page itself changes its `<script>` tag.
fn islands_only(old: &Files, new: &Files) -> bool {
    let ours = |path: &str| {
        path.ends_with(".css")
            || path
                .strip_prefix(ASSETS_DIR)
                .is_some_and(|rest| rest.starts_with("/chunks/") || rest.ends_with(".js"))
            || path.ends_with("/scripts-licenses.txt")
    };
    same_but(old, new, &ours, &|html| {
        without_island_scripts(&without_links(html, &[".css", "\"modulepreload\""]))
    })
}

/// `html` without the URLs in the islands' `data-island`, up to the hash
/// in the name.
fn without_island_scripts(html: &str) -> String {
    const ATTRIBUTE: &str = " data-island=\"";
    const HASH: usize = ".0123456789.js".len();
    let mut parts = html.split(ATTRIBUTE);
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let end = part.find('"').unwrap_or(0);
        out.push_str(ATTRIBUTE);
        out.push_str(part.get(..end.saturating_sub(HASH)).unwrap_or_default());
        out.push_str(&part[end..]);
    }
    out
}

/// Whether the files are the same, but for those `leave_out` names and what
/// `rest_of` takes out of pages. The search files, which follow later, are
/// left out.
fn same_but(
    old: &Files,
    new: &Files,
    leave_out: &dyn Fn(&str) -> bool,
    rest_of: &dyn Fn(&str) -> String,
) -> bool {
    let same = |a: &OutputFile, b: &OutputFile| match (a, b) {
        (OutputFile::Page { html: a, .. }, OutputFile::Page { html: b, .. }) => {
            Arc::ptr_eq(a, b) || a == b || rest_of(a) == rest_of(b)
        }
        (OutputFile::Data(a), OutputFile::Data(b)) => Arc::ptr_eq(a, b) || a == b,
        (OutputFile::Copy(a), OutputFile::Copy(b)) => a == b,
        _ => false,
    };
    let paths = old
        .keys()
        .chain(new.keys().filter(|path| !old.contains_key(*path)));
    paths
        .filter(|path| !is_search_file(path) && !leave_out(path))
        .all(|path| match (old.get(path), new.get(path)) {
            (Some(a), Some(b)) => same(a, b),
            _ => false,
        })
}

/// `html` without the `<link>` tags that contain one of `marks`: `.css` for
/// stylesheets.
fn without_links(html: &str, marks: &[&str]) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find("<link") {
        let Some(length) = rest[start..].find('>') else {
            break;
        };
        let tag = &rest[start..=start + length];
        out.push_str(&rest[..start]);
        if !marks.iter().any(|mark| tag.contains(mark)) {
            out.push_str(tag);
        }
        rest = &rest[start + length + 1..];
    }
    out.push_str(rest);
    out
}

/// The search files being served, to serve again until a rebuild's index
/// is made.
fn search_files(state: &AppState) -> Vec<SiteAsset> {
    let files = state.files.read().expect("not poisoned").clone();
    let Some(files) = files else {
        return Vec::new();
    };
    let mut found: Vec<SiteAsset> = files
        .iter()
        .filter(|(path, _)| is_search_file(path))
        .filter_map(|(path, file)| match file {
            OutputFile::Data(data) => Some(SiteAsset {
                url: format!("/{path}"),
                data: data.clone(),
            }),
            _ => None,
        })
        .collect();
    found.sort_by(|a, b| a.url.cmp(&b.url));
    found
}

/// Makes the search index on its own thread and swaps it into `served`,
/// unless a newer build is served by then (it makes its own).
fn index_later(pending: PendingSearch, served: Arc<Files>, state: AppState, report: Reporter) {
    std::thread::spawn(move || match pending.run() {
        Ok(index) => {
            let mut current = state.files.write().expect("not poisoned");
            if !current
                .as_ref()
                .is_some_and(|now| Arc::ptr_eq(now, &served))
            {
                return;
            }
            let mut files: Files = served
                .iter()
                .filter(|(path, _)| !is_search_file(path))
                .map(|(path, file)| (path.clone(), file.clone()))
                .collect();
            for asset in index {
                files.insert(
                    asset.url.trim_start_matches('/').to_owned(),
                    OutputFile::Data(asset.data),
                );
            }
            *current = Some(Arc::new(files));
        }
        Err(message) => report(Event::SearchFailed(&message)),
    });
}

/// Remembers the errors of a failed build and shows them in browsers.
fn fail(state: &AppState, errors: &[typeset_typst::Diagnostic]) {
    let json: Arc<str> = errors_json(errors).into();
    *state.errors.write().expect("not poisoned") = Some(json.clone());
    let _ = state.messages.send(Message::Errors(json));
}

/// Diagnostics as JSON for the error panel.
fn errors_json(errors: &[typeset_typst::Diagnostic]) -> String {
    let errors: Vec<serde_json::Value> = errors
        .iter()
        .map(|error| {
            serde_json::json!({
                "message": error.message,
                "hints": error.hints,
                "location": error.location.as_ref().map(|location| serde_json::json!({
                    "file": location.file,
                    "line": location.line,
                    "column": location.column,
                    "line_text": location.line_text,
                    "length": location.length,
                })),
            })
        })
        .collect();
    serde_json::Value::Array(errors).to_string()
}

/// `/__typeset/events`: `reload` after a successful build (`css` if only
/// stylesheets changed, `islands` if only they and islands' scripts did), `errors` after a failed one; a browser connecting while the site has errors gets them
/// first.
async fn events(
    State(state): State<AppState>,
) -> Sse<impl tokio_stream::Stream<Item = Result<SseEvent, Infallible>>> {
    let current = state.errors.read().expect("not poisoned").clone();
    let first = tokio_stream::iter(current.map(Message::Errors));
    let later = BroadcastStream::new(state.messages.subscribe()).filter_map(|message| message.ok());
    let stream = first.chain(later).map(|message| {
        Ok(match message {
            // Browsers drop an event without data.
            Message::Reload => SseEvent::default().event("reload").data("reload"),
            Message::Styles => SseEvent::default().event("css").data("css"),
            Message::Islands => SseEvent::default().event("islands").data("islands"),
            Message::Errors(json) => SseEvent::default().event("errors").data(json.as_ref()),
        })
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}

/// Every other path: a file of the site.
async fn file(State(state): State<AppState>, uri: Uri) -> Response {
    let files = state.files.read().expect("not poisoned").clone();
    let Some(files) = files else {
        return page(
            StatusCode::SERVICE_UNAVAILABLE,
            "The site has errors; this page reloads once they are fixed.",
        );
    };
    let Ok(path) = percent_decode_str(uri.path()).decode_utf8() else {
        return page(StatusCode::BAD_REQUEST, "The address is not valid UTF-8.");
    };
    let key = path.trim_start_matches('/');
    let key = if key.is_empty() || key.ends_with('/') {
        format!("{key}index.html")
    } else {
        key.to_owned()
    };
    match files.get(&key) {
        Some(found) => respond(&key, found).await,
        None if files.contains_key(&format!("{key}/index.html")) => Response::builder()
            .status(StatusCode::MOVED_PERMANENTLY)
            .header(header::LOCATION, format!("{}/", uri.path()))
            .body(Body::empty())
            .expect("valid response"),
        None => match not_found_page(&files, &key) {
            Some((path, found)) => {
                let mut response = respond(path, found).await;
                *response.status_mut() = StatusCode::NOT_FOUND;
                response
            }
            None => page(StatusCode::NOT_FOUND, "There is no page at this address."),
        },
    }
}

/// The site's 404 page for a missing file: the one of the language folder
/// the address is in (`en/404.html`), else `404.html`.
fn not_found_page<'a>(files: &'a Files, key: &str) -> Option<(&'a str, &'a OutputFile)> {
    let folder = key.split_once('/').map(|(first, _)| first);
    folder
        .map(|folder| format!("{folder}/404.html"))
        .into_iter()
        .chain(["404.html".to_owned()])
        .find_map(|candidate| files.get_key_value(&candidate))
        .map(|(path, file)| (path.as_str(), file))
}

async fn respond(path: &str, file: &OutputFile) -> Response {
    let body = match file {
        OutputFile::Page { html, .. } => Body::from(inject(html)),
        OutputFile::Data(data) => Body::from(data.to_vec()),
        OutputFile::Copy(source) => match tokio::fs::read(source).await {
            Ok(data) => Body::from(data),
            Err(err) => {
                return page(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    &format!("Cannot read `{}`: {err}", source.display()),
                );
            }
        },
    };
    Response::builder()
        .header(header::CONTENT_TYPE, content_type(path))
        .header(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))
        .body(body)
        .expect("valid response")
}

/// A short HTML message that reloads with the site.
fn page(status: StatusCode, message: &str) -> Response {
    let html = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>typeset dev</title></head>\
         <body><p>{message}</p></body></html>"
    );
    (
        status,
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        inject(&html),
    )
        .into_response()
}

/// The page with the live reload script before `</body>`.
fn inject(html: &str) -> String {
    match html.rfind("</body>") {
        Some(end) => format!(
            "{}<script>{LIVE_SCRIPT}</script>\n{}",
            &html[..end],
            &html[end..]
        ),
        None => format!("{html}<script>{LIVE_SCRIPT}</script>"),
    }
}

/// The media type of a file, by its extension.
pub fn content_type(path: &str) -> &'static str {
    let extension = path
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase());
    match extension.as_deref() {
        Some("html" | "htm") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("json" | "map") => "application/json",
        Some("xml") => "application/xml",
        Some("txt") => "text/plain; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("avif") => "image/avif",
        Some("ico") => "image/x-icon",
        Some("pdf") => "application/pdf",
        Some("woff2") => "font/woff2",
        Some("woff") => "font/woff",
        Some("ttf") => "font/ttf",
        Some("otf") => "font/otf",
        Some("mp4") => "video/mp4",
        Some("webm") => "video/webm",
        Some("mp3") => "audio/mpeg",
        Some("wasm") => "application/wasm",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn injects_the_reload_script() {
        assert_eq!(
            inject("<html><body><p>x</p></body></html>"),
            format!("<html><body><p>x</p><script>{LIVE_SCRIPT}</script>\n</body></html>")
        );
        assert_eq!(
            inject("<p>x</p>"),
            format!("<p>x</p><script>{LIVE_SCRIPT}</script>")
        );
    }

    #[test]
    fn missing_files_get_the_404_page_of_their_language() {
        let file = || OutputFile::Data(Arc::from(&b""[..]));
        let mut files: Files = HashMap::new();
        files.insert("404.html".into(), file());
        files.insert("en/404.html".into(), file());
        let found =
            |files: &Files, key: &str| not_found_page(files, key).map(|(path, _)| path.to_owned());
        assert_eq!(found(&files, "x/index.html").as_deref(), Some("404.html"));
        assert_eq!(
            found(&files, "en/x/index.html").as_deref(),
            Some("en/404.html")
        );
        assert_eq!(found(&files, "nope.png").as_deref(), Some("404.html"));
        files.clear();
        assert_eq!(found(&files, "x/index.html"), None);
    }

    #[test]
    fn changes_of_island_scripts_are_told_apart() {
        let site = |island: &str, script: &str, text: &str| -> Files {
            let html = format!(
                "<link rel=\"modulepreload\" href=\"/assets/a.{island}.js\">\
                 <p data-island=\"/assets/a.{island}.js\" data-load=\"load\">{text}</p>\
                 <script type=\"module\" src=\"/assets/main.{script}.js\"></script>"
            );
            let page = OutputFile::Page {
                url: "/".into(),
                html: html.into(),
            };
            let data = |text: &str| OutputFile::Data(Arc::from(text.as_bytes()));
            HashMap::from([
                ("index.html".into(), page),
                (format!("assets/a.{island}.js"), data(island)),
                (format!("assets/main.{script}.js"), data(script)),
                (format!("assets/chunks/x.{island}.wasm"), data(island)),
            ])
        };
        let old = site("0123456789", "aaaaaaaaaa", "Hi");
        assert!(islands_only(&old, &site("abcdef0123", "aaaaaaaaaa", "Hi")));
        // A script of the page, or the page itself.
        assert!(!islands_only(&old, &site("0123456789", "bbbbbbbbbb", "Hi")));
        assert!(!islands_only(&old, &site("abcdef0123", "aaaaaaaaaa", "Ho")));
        // Another island in its place.
        let mut other = site("0123456789", "aaaaaaaaaa", "Hi");
        if let Some(OutputFile::Page { html, .. }) = other.get_mut("index.html") {
            *html = html.replace("/assets/a.", "/assets/b.").into();
        }
        assert!(!islands_only(&old, &other));

        assert!(is_asset(Path::new("assets/islands/a.ts")));
        assert!(is_asset(Path::new("themes/docs/assets/a.ts")));
        assert!(!is_asset(Path::new("themes/docs/templates/a.html")));
        assert!(!is_asset(Path::new("content/assets/a.ts")));
    }

    #[test]
    fn only_stylesheet_changes_are_told_apart() {
        let page = |html: &str| OutputFile::Page {
            url: "/".into(),
            html: Arc::from(html),
        };
        let data = |bytes: &[u8]| OutputFile::Data(Arc::from(bytes));
        let site = |css: &str, html: &str, image: &[u8]| -> Files {
            HashMap::from([
                (format!("assets/main.{css}.css"), data(css.as_bytes())),
                ("index.html".into(), page(html)),
                ("a.png".into(), data(image)),
                (format!("pagefind/{css}.pf"), data(b"index")),
            ])
        };
        let html = |css: &str, text: &str| {
            format!(
                "<head><link rel=\"icon\" href=\"/a.png\">\
                 <link rel=\"stylesheet\" href=\"/assets/main.{css}.css\" \
                 integrity=\"sha384-{css}\"></head><p>{text}</p>"
            )
        };
        let old = site("aa", &html("aa", "Hi"), b"png");
        assert!(styles_only(&old, &old));
        // A new stylesheet, and pages that differ only in loading it.
        assert!(styles_only(&old, &site("bb", &html("bb", "Hi"), b"png")));
        // Anything else is a reload.
        assert!(!styles_only(&old, &site("bb", &html("bb", "Ho"), b"png")));
        assert!(!styles_only(&old, &site("aa", &html("aa", "Hi"), b"gif")));
        let mut more = old.clone();
        more.insert("b.html".into(), page("<p>B</p>"));
        assert!(!styles_only(&old, &more));
        assert!(!styles_only(&more, &old));

        assert_eq!(
            without_links(&html("aa", "Hi"), &[".css"]),
            "<head><link rel=\"icon\" href=\"/a.png\"></head><p>Hi</p>"
        );
    }

    #[test]
    fn errors_as_json() {
        let error = typeset_typst::Diagnostic {
            severity: typeset_typst::Severity::Error,
            message: "expected <expression>".into(),
            hints: vec!["try this".into()],
            location: Some(typeset_typst::SourceLocation {
                file: "content/a.typ".into(),
                line: 2,
                column: 9,
                line_text: "#let x =".into(),
                length: 1,
            }),
        };
        let plain = typeset_typst::Diagnostic::error("no location");
        assert_eq!(
            errors_json(&[error, plain]),
            "[{\"message\":\"expected <expression>\",\"hints\":[\"try this\"],\
             \"location\":{\"file\":\"content/a.typ\",\"line\":2,\"column\":9,\
             \"line_text\":\"#let x =\",\"length\":1}},\
             {\"message\":\"no location\",\"hints\":[],\"location\":null}]"
        );
    }

    #[test]
    fn sources() {
        let root = Path::new("/site");
        assert!(is_source(root, Path::new("/site/content/a.typ")));
        assert!(is_source(root, Path::new("/site/site.toml")));
        assert!(!is_source(root, Path::new("/site/dist/index.html")));
        assert!(!is_source(root, Path::new("/site/.git/index")));
        assert!(!is_source(root, Path::new("/site/.dist.tmp/x")));
        assert!(!is_source(root, Path::new("/site/node_modules/a/index.js")));
        // Being written by the admin panel.
        assert!(!is_source(root, Path::new("/site/content/.typeset-0123")));
        assert!(!is_source(root, Path::new("/elsewhere/a.typ")));
        assert!(is_source(root, Path::new("/site/themes/docs/theme.toml")));
        assert!(is_source(
            root,
            Path::new("/site/themes/docs/static/.well-known/x")
        ));
        assert!(!is_source(root, Path::new("/site/themes/docs/.git/index")));
    }
}
