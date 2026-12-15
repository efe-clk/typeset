//! The panel's interface: `ui/`, TypeScript and Preact compiled by typeset's
//! own asset pipeline into `bundle/`, whose files `build.rs` puts into the
//! binary. `cargo test -p typeset-admin --test bundle` says when the bundle
//! is older than its sources, and makes a new one with `UPDATE_BUNDLE=1`.

use axum::extract::Path;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};

use crate::access::random_hex;
use crate::panel::Panel;
use crate::preferences::Lang;

/// The parameter of the link that holds the key.
pub(crate) const KEY_PARAMETER: &str = "key";

/// The compiled interface: path and content.
static FILES: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/bundle.rs"));

/// The published path of the asset `name` (`app.css`), whose file name also
/// has the hash of its contents: `assets/app.3f9a1c2b7d.css`.
fn published(name: &str) -> &'static str {
    let (stem, extension) = name.rsplit_once('.').unwrap_or((name, ""));
    FILES
        .iter()
        .map(|(path, _)| *path)
        .find(|path| {
            path.strip_prefix("assets/")
                .and_then(|path| path.strip_prefix(stem)?.strip_prefix('.'))
                .and_then(|path| path.strip_suffix(extension)?.strip_suffix('.'))
                .is_some_and(|hash| !hash.contains(['.', '/']))
        })
        .unwrap_or_default()
}

/// The interface's page, for the session with `token`: in the language and
/// colours chosen, from its first moment on.
pub(crate) fn page(panel: &Panel, token: &str, headers: &HeaderMap) -> Response {
    let preferences = panel.preferences.get();
    let lang = preferences.lang.unwrap_or_else(|| {
        let accepted = headers.get(header::ACCEPT_LANGUAGE);
        Lang::of_browser(accepted.and_then(|it| it.to_str().ok()).unwrap_or_default())
    });
    let mut root = format!("lang=\"{}\"", lang.code());
    if let Some(theme) = preferences.theme {
        root += &format!(" data-theme=\"{}\"", theme.name());
    }
    if !preferences.letters {
        root += " data-letters=\"off\"";
    }
    let head = format!(
        "<meta name=\"typeset-token\" content=\"{token}\">\n\
         <script type=\"module\" src=\"/{}\"></script>",
        published("app.js")
    );
    html(
        StatusCode::OK,
        &root,
        &head,
        "<div id=\"app\"></div>",
        panel.site_url.trim_end_matches('/'),
    )
}

/// What is shown without a session.
pub(crate) fn locked() -> Response {
    html(
        StatusCode::UNAUTHORIZED,
        "lang=\"en\"",
        "",
        "<main class=\"locked\"><h1>Typeset</h1>\n\
         <p lang=\"tr\">Panel kilitli. <code>typeset admin</code> komutunun gösterdiği bağlantıyı açın.</p>\n\
         <p lang=\"en\">The panel is locked. Open the link that <code>typeset admin</code> shows.</p></main>",
        "",
    )
}

/// A page with the panel's policy: nothing but the panel's own files, and
/// `frames` (the site, for the preview). `root` are the attributes of
/// `<html>`.
fn html(status: StatusCode, root: &str, head: &str, body: &str, frames: &str) -> Response {
    // For the styles the editor makes at run time.
    let nonce = random_hex::<16>();
    let policy = format!(
        "default-src 'none'; script-src 'self'; style-src 'self' 'nonce-{nonce}'; \
         font-src 'self'; img-src 'self' blob: data:; connect-src 'self'; \
         frame-src {frames}; form-action 'self'; base-uri 'none'; frame-ancestors 'none'",
        frames = if frames.is_empty() { "'none'" } else { frames },
    );
    let page = format!(
        "<!doctype html>\n<html {root}>\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <meta name=\"typeset-nonce\" content=\"{nonce}\">\n\
         <title>Typeset</title>\n\
         <link rel=\"stylesheet\" href=\"/{styles}\">\n{head}\n</head>\n\
         <body>\n{body}\n</body>\n</html>\n",
        styles = published("app.css"),
    );
    (
        status,
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8".to_owned()),
            (header::CONTENT_SECURITY_POLICY, policy),
        ],
        page,
    )
        .into_response()
}

/// `/assets/…`: a file of the interface. Its name changes with its contents.
pub(crate) async fn asset(Path(path): Path<String>) -> Response {
    let path = format!("assets/{path}");
    match FILES.binary_search_by_key(&path.as_str(), |(path, _)| path) {
        Ok(found) => (
            [
                (header::CONTENT_TYPE, typeset_server::content_type(&path)),
                (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
            ],
            FILES[found].1,
        )
            .into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}
