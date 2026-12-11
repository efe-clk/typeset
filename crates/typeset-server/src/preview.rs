//! `typeset preview`: serve a built site (`dist/`) the way the deployed Caddy
//! server does (`deploy/Caddyfile`), without Caddy.
//!
//! - Files are read from disk on every request; nothing is cached or
//!   changed, and no script is added.
//! - The redirects of `_redirects.caddy` (`redir <from> <to> permanent`)
//!   answer with a 301 before any file, as Caddy's `redir` does. The file
//!   itself is not served: the Dockerfile takes it out of the published
//!   folder.
//! - `/folder/` serves `folder/index.html`; `/folder` (an existing folder)
//!   redirects to `/folder/`.
//! - A missing file gets the 404 page of the first path segment
//!   (`/en/x/` → `en/404.html`), else `404.html`, with status 404: the
//!   Caddyfile's `try_files /{path.0}/404.html /404.html`.

use std::collections::HashMap;
use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{StatusCode, Uri, header};
use axum::response::Response;
use axum::routing::get;
use percent_encoding::percent_decode_str;
use typeset_site::aliases::CADDY_FILE;

use crate::content_type;

/// How to run the preview server.
pub struct PreviewOptions {
    /// The built site (`dist/`).
    pub dir: PathBuf,
    /// Where to listen; port 0 picks a free port.
    pub address: SocketAddr,
}

#[derive(Clone)]
struct Preview {
    dir: Arc<Path>,
    /// Redirects by the path they answer.
    redirects: Arc<HashMap<String, String>>,
}

/// Serves `options.dir` until Ctrl+C; `listening` gets the server's URL.
pub fn preview(options: PreviewOptions, listening: impl FnOnce(&str)) -> Result<(), String> {
    let dir = std::fs::canonicalize(&options.dir)
        .map_err(|err| format!("cannot open `{}`: {err}", options.dir.display()))?;
    let redirects = match std::fs::read_to_string(dir.join(CADDY_FILE)) {
        Ok(text) => parse_redirects(&text),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => HashMap::new(),
        Err(err) => return Err(format!("cannot read `{CADDY_FILE}`: {err}")),
    };
    let listener = TcpListener::bind(options.address)
        .map_err(|err| format!("cannot listen at {}: {err}", options.address))?;
    let address = listener
        .local_addr()
        .map_err(|err| format!("cannot read the server address: {err}"))?;
    let url = format!("http://{address}/");
    let state = Preview {
        dir: dir.into(),
        redirects: Arc::new(redirects),
    };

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
        let app = Router::new().fallback(get(serve)).with_state(state);
        listening(&url);
        axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = tokio::signal::ctrl_c().await;
            })
            .await
            .map_err(|err| format!("the server stopped: {err}"))
    })
}

/// The `redir <from> <to> …` lines of a Caddy redirects file.
fn parse_redirects(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            match (words.next(), words.next(), words.next()) {
                (Some("redir"), Some(from), Some(to)) => Some((from.to_owned(), to.to_owned())),
                _ => None,
            }
        })
        .collect()
}

async fn serve(State(state): State<Preview>, uri: Uri) -> Response {
    let Ok(path) = percent_decode_str(uri.path()).decode_utf8() else {
        return message(StatusCode::BAD_REQUEST, "The address is not valid UTF-8.");
    };
    if let Some(to) = state.redirects.get(path.as_ref()) {
        return redirect(StatusCode::MOVED_PERMANENTLY, to);
    }
    match resolve(&state.dir, &path) {
        Found::File(file) => respond(StatusCode::OK, &file).await,
        Found::Folder => redirect(StatusCode::PERMANENT_REDIRECT, &format!("{path}/")),
        Found::Nothing => match not_found_page(&state.dir, &path) {
            Some(file) => respond(StatusCode::NOT_FOUND, &file).await,
            None => message(StatusCode::NOT_FOUND, "There is no page at this address."),
        },
    }
}

/// What a request path names in the site folder.
#[derive(Debug, PartialEq)]
enum Found {
    File(PathBuf),
    /// A folder asked for without the trailing `/`.
    Folder,
    Nothing,
}

fn resolve(dir: &Path, path: &str) -> Found {
    let relative = path.trim_start_matches('/');
    if relative == CADDY_FILE {
        return Found::Nothing;
    }
    let Some(target) = inside(dir, relative) else {
        return Found::Nothing;
    };
    if relative.is_empty() || relative.ends_with('/') {
        let index = target.join("index.html");
        return if index.is_file() {
            Found::File(index)
        } else {
            Found::Nothing
        };
    }
    if target.is_file() {
        Found::File(target)
    } else if target.join("index.html").is_file() {
        Found::Folder
    } else {
        Found::Nothing
    }
}

/// `relative` below `dir`, unless it leaves it (`..`, a backslash, or a
/// link pointing outside).
fn inside(dir: &Path, relative: &str) -> Option<PathBuf> {
    let mut target = dir.to_path_buf();
    for segment in relative.split('/').filter(|s| !s.is_empty()) {
        if segment == "." || segment == ".." || segment.contains('\\') {
            return None;
        }
        target.push(segment);
    }
    match std::fs::canonicalize(&target) {
        Ok(real) if real.starts_with(dir) => Some(target),
        Ok(_) => None,
        // Missing: nothing to escape through.
        Err(_) => Some(target),
    }
}

/// The 404 page of the first path segment's folder, else the site's.
fn not_found_page(dir: &Path, path: &str) -> Option<PathBuf> {
    let first = path.trim_start_matches('/').split('/').next().unwrap_or("");
    [format!("{first}/404.html"), "404.html".to_owned()]
        .into_iter()
        .filter(|candidate| !candidate.starts_with('/'))
        .filter_map(|candidate| inside(dir, &candidate))
        .find(|file| file.is_file())
}

async fn respond(status: StatusCode, file: &Path) -> Response {
    match tokio::fs::read(file).await {
        Ok(data) => Response::builder()
            .status(status)
            .header(header::CONTENT_TYPE, content_type(&file.to_string_lossy()))
            .header(header::CACHE_CONTROL, "no-store")
            .body(Body::from(data))
            .expect("valid response"),
        Err(err) => message(
            StatusCode::INTERNAL_SERVER_ERROR,
            &format!("Cannot read `{}`: {err}", file.display()),
        ),
    }
}

fn redirect(status: StatusCode, to: &str) -> Response {
    Response::builder()
        .status(status)
        .header(header::LOCATION, to)
        .body(Body::empty())
        .expect("valid response")
}

fn message(status: StatusCode, text: &str) -> Response {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(format!("{text}\n")))
        .expect("valid response")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_caddy_redirects() {
        let redirects =
            parse_redirects("redir /old/ /new/ permanent\n\nredir /a.html /b/ permanent\n");
        assert_eq!(redirects.get("/old/").map(String::as_str), Some("/new/"));
        assert_eq!(redirects.get("/a.html").map(String::as_str), Some("/b/"));
        assert_eq!(redirects.len(), 2);
    }

    #[test]
    fn resolves_paths_like_caddy() {
        let dir = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        std::fs::create_dir_all(root.join("posts")).unwrap();
        std::fs::write(root.join("index.html"), "home").unwrap();
        std::fs::write(root.join("posts/index.html"), "posts").unwrap();
        std::fs::write(root.join(CADDY_FILE), "").unwrap();

        assert_eq!(resolve(&root, "/"), Found::File(root.join("index.html")));
        assert_eq!(
            resolve(&root, "/posts/"),
            Found::File(root.join("posts/index.html"))
        );
        assert_eq!(resolve(&root, "/posts"), Found::Folder);
        assert_eq!(resolve(&root, "/nope/"), Found::Nothing);
        assert_eq!(resolve(&root, "/../etc/passwd"), Found::Nothing);
        assert_eq!(resolve(&root, &format!("/{CADDY_FILE}")), Found::Nothing);
    }

    #[test]
    fn missing_files_get_the_404_page_of_their_folder() {
        let dir = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        std::fs::create_dir_all(root.join("en")).unwrap();
        std::fs::write(root.join("404.html"), "").unwrap();
        std::fs::write(root.join("en/404.html"), "").unwrap();
        assert_eq!(not_found_page(&root, "/x/"), Some(root.join("404.html")));
        assert_eq!(
            not_found_page(&root, "/en/x/"),
            Some(root.join("en/404.html"))
        );
        assert_eq!(not_found_page(&root, "/"), Some(root.join("404.html")));
    }
}
