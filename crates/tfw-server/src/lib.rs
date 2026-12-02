//! Development server: `tfw dev`.
//!
//! - The site is built in memory and served from there; nothing is written.
//! - The server listens first, so the site is built with its address as
//!   `base_url` and every link works locally.
//! - A file watcher rebuilds the site when the project changes (changes
//!   within 100 ms are taken together). If the build succeeds, it replaces
//!   the served site and browsers reload; if not, the last good site stays.
//! - HTML pages get a small script that listens to `/__tfw/events`
//!   (Server-Sent Events) and reloads the page. It exists only here, never in
//!   `tfw build`.
//!
//! Tokio lives only in this crate; building stays synchronous, on its own
//! thread.

use std::collections::HashMap;
use std::convert::Infallible;
use std::net::{SocketAddr, TcpListener};
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, Uri, header};
use axum::response::sse::{Event as SseEvent, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use notify_debouncer_full::notify::{EventKind, RecursiveMode};
use notify_debouncer_full::{DebounceEventResult, new_debouncer};
use percent_encoding::percent_decode_str;
use tfw_site::build::Build;
use tfw_site::config::Override;
use tfw_site::output::{DEFAULT_OUT_DIR, OutputFile};
use tfw_site::{Site, SiteOptions};
use tokio::sync::broadcast;
use tokio_stream::StreamExt;
use tokio_stream::wrappers::BroadcastStream;

/// The path of the live reload events.
const EVENTS_PATH: &str = "/__tfw/events";

/// Reloads the page when the server says so.
const RELOAD_SCRIPT: &str = "<script>(() => { const events = new EventSource(\"/__tfw/events\"); \
     events.addEventListener(\"reload\", () => location.reload()); })();</script>";

/// How to run the server.
pub struct DevOptions {
    /// The site folder.
    pub root: PathBuf,
    /// How to load the site; `base_url` is replaced by the server's address.
    pub site: SiteOptions,
    /// Where to listen; port 0 picks a free port.
    pub address: SocketAddr,
}

/// What happens, for the command line to show.
pub enum Event<'a> {
    /// The server listens at this URL.
    Listening(&'a str),
    /// The site was built after `changed` files changed (none for the
    /// first build); `served` says whether it is now being served.
    Built {
        build: &'a Build,
        changed: &'a [PathBuf],
        elapsed: Duration,
        served: bool,
    },
    /// The site could not be loaded (`site.toml`, templates, ...).
    LoadFailed(&'a str),
}

/// Shows events to the user.
pub type Reporter = Arc<dyn Fn(Event<'_>) + Send + Sync>;

/// The files being served, by path without the leading `/`.
type Files = HashMap<String, OutputFile>;

#[derive(Clone)]
struct AppState {
    files: Arc<RwLock<Option<Arc<Files>>>>,
    reload: broadcast::Sender<()>,
}

/// Runs the server until Ctrl+C.
pub fn serve(mut options: DevOptions, report: Reporter) -> Result<(), String> {
    // The watcher reports absolute paths, so compare with an absolute root.
    options.root = std::fs::canonicalize(&options.root)
        .map_err(|err| format!("cannot open `{}`: {err}", options.root.display()))?;
    let listener = TcpListener::bind(options.address)
        .map_err(|err| format!("cannot listen at {}: {err}", options.address))?;
    let address = listener
        .local_addr()
        .map_err(|err| format!("cannot read the server address: {err}"))?;
    let url = format!("http://{address}/");

    let mut site_options = options.site;
    site_options
        .config
        .overrides
        .push(Override::new("tfw dev", "base_url", url.as_str()));

    let state = AppState {
        files: Arc::new(RwLock::new(None)),
        reload: broadcast::channel(16).0,
    };

    // The first build, before serving.
    rebuild(&options.root, &site_options, &state, &report, &[]);

    // Rebuild when files change.
    let (changes, received) = mpsc::channel::<Vec<PathBuf>>();
    let root = options.root.clone();
    let mut debouncer = new_debouncer(
        Duration::from_millis(100),
        None,
        move |result: DebounceEventResult| {
            let Ok(events) = result else { return };
            let paths: Vec<PathBuf> = events
                .iter()
                .filter(|event| {
                    matches!(
                        event.kind,
                        EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)
                    )
                })
                .flat_map(|event| event.paths.iter())
                .filter(|path| is_source(&root, path))
                .cloned()
                .collect();
            if !paths.is_empty() {
                let _ = changes.send(paths);
            }
        },
    )
    .map_err(|err| format!("cannot watch the site folder: {err}"))?;
    debouncer
        .watch(&options.root, RecursiveMode::Recursive)
        .map_err(|err| format!("cannot watch `{}`: {err}", options.root.display()))?;
    {
        let state = state.clone();
        let report = report.clone();
        let root = options.root.clone();
        std::thread::spawn(move || {
            while let Ok(mut changed) = received.recv() {
                // Take every change that arrived meanwhile.
                while let Ok(more) = received.try_recv() {
                    changed.extend(more);
                }
                // Show paths relative to the site.
                for path in &mut changed {
                    if let Ok(relative) = path.strip_prefix(&root) {
                        *path = relative.to_owned();
                    }
                }
                changed.sort();
                changed.dedup();
                rebuild(&root, &site_options, &state, &report, &changed);
            }
        });
    }

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|err| format!("cannot start the server: {err}"))?;
    runtime.block_on(async move {
        listener
            .set_nonblocking(true)
            .map_err(|err| format!("cannot start the server: {err}"))?;
        let listener = tokio::net::TcpListener::from_std(listener)
            .map_err(|err| format!("cannot start the server: {err}"))?;
        let app = Router::new()
            .route(EVENTS_PATH, get(events))
            .fallback(get(file))
            .with_state(state);
        report(Event::Listening(&url));
        axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = tokio::signal::ctrl_c().await;
            })
            .await
            .map_err(|err| format!("the server stopped: {err}"))
    })?;
    drop(debouncer);
    Ok(())
}

/// Whether a changed path can affect the site: not the output, tfw's cache,
/// version control or other hidden folders.
fn is_source(root: &Path, path: &Path) -> bool {
    let Ok(relative) = path.strip_prefix(root) else {
        return false;
    };
    match relative.components().next() {
        Some(Component::Normal(first)) => {
            let first = first.to_string_lossy();
            !first.starts_with('.') && first != DEFAULT_OUT_DIR && first != "target"
        }
        _ => false,
    }
}

/// Loads and builds the site; serves the result if it has no errors.
fn rebuild(
    root: &Path,
    options: &SiteOptions,
    state: &AppState,
    report: &Reporter,
    changed: &[PathBuf],
) {
    let started = Instant::now();
    let site = match Site::load(root, options) {
        Ok(site) => site,
        Err(err) => {
            report(Event::LoadFailed(&err.to_string()));
            return;
        }
    };
    let build = site.build();
    let served = build.succeeded();
    if served && let Some(output) = &build.output {
        let files: Files = output
            .files
            .iter()
            .map(|(path, file)| (path.clone(), file.clone()))
            .collect();
        *state.files.write().expect("not poisoned") = Some(Arc::new(files));
        let _ = state.reload.send(());
    }
    report(Event::Built {
        build: &build,
        changed,
        elapsed: started.elapsed(),
        served,
    });
    // Keep the memory of Typst's caches in check between builds.
    comemo::evict(10);
}

/// `/__tfw/events`: a `reload` event after every successful build.
async fn events(
    State(state): State<AppState>,
) -> Sse<impl tokio_stream::Stream<Item = Result<SseEvent, Infallible>>> {
    let stream = BroadcastStream::new(state.reload.subscribe())
        .filter_map(|message| message.ok())
        .map(|()| Ok(SseEvent::default().event("reload").data("")));
    Sse::new(stream).keep_alive(KeepAlive::default())
}

/// Every other path: a file of the site.
async fn file(State(state): State<AppState>, uri: Uri) -> Response {
    let files = state.files.read().expect("not poisoned").clone();
    let Some(files) = files else {
        return page(
            StatusCode::SERVICE_UNAVAILABLE,
            "The site has errors. See the terminal; this page reloads once they are fixed.",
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
        None => page(StatusCode::NOT_FOUND, "There is no page at this address."),
    }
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
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>tfw dev</title></head>\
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
        Some(end) => format!("{}{RELOAD_SCRIPT}\n{}", &html[..end], &html[end..]),
        None => format!("{html}{RELOAD_SCRIPT}"),
    }
}

/// The media type of a file, by its extension.
fn content_type(path: &str) -> &'static str {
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
            format!("<html><body><p>x</p>{RELOAD_SCRIPT}\n</body></html>")
        );
        assert_eq!(inject("<p>x</p>"), format!("<p>x</p>{RELOAD_SCRIPT}"));
    }

    #[test]
    fn sources() {
        let root = Path::new("/site");
        assert!(is_source(root, Path::new("/site/content/a.typ")));
        assert!(is_source(root, Path::new("/site/site.toml")));
        assert!(!is_source(root, Path::new("/site/dist/index.html")));
        assert!(!is_source(root, Path::new("/site/.git/index")));
        assert!(!is_source(root, Path::new("/site/.dist.tmp/x")));
        assert!(!is_source(root, Path::new("/elsewhere/a.typ")));
    }
}
