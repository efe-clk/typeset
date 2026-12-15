//! The panel's addresses: the interface and its JSON API, `/api/v1/`.
//!
//! | Request | Answer |
//! |---|---|
//! | `GET status` | the versions, where the site is served, the last builds |
//! | `GET events` | Server-Sent Events: `build` (how the last builds went), `changed` (paths) |
//! | `GET overview` | the pages and what needs correcting ([`crate::overview`]); `null` before the first build ends |
//! | `GET git` | the repository ([`crate::git`]); `null` without one |
//! | `GET files/<path>` | a text file: `path`, `text`, `hash` |
//! | `PUT files/<path>` | saves `text` over the version `base` (a new file without it): `hash` |
//! | `DELETE files/<path>` | deletes the version `base` |
//! | `GET thumbnail/<path>` | a small copy of a picture of the site |
//! | `POST pages` | a new page, a draft called `title`, at `path`: `hash` |
//! | `POST edits` | makes corrections ([`crate::edits`]), all or none: `files` |
//! | `POST check` | builds the site as it is published; `overview` has what that found |
//! | `PUT preferences` | how the panel looks ([`crate::preferences`]) |
//!
//! An error is `{ "error": { "code", "message" } }`; the interface has its
//! own words for each code. A save over a file that changed since it was
//! opened answers 409 `conflict` with the file as it is now (`current`).

use std::convert::Infallible;
use std::sync::Arc;

use axum::extract::rejection::JsonRejection;
use axum::extract::{DefaultBodyLimit, Path, Query, Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::sse::{Event as SseEvent, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use tokio_stream::StreamExt;
use tokio_stream::wrappers::BroadcastStream;

use crate::access::Refusal;
use crate::edits::{self, Edit, EditError};
use crate::files::{FileError, MAX_TEXT, SitePath};
use crate::overview::Overview;
use crate::panel::{Checked, News, Panel, Seen};
use crate::preferences::Preferences;
use crate::{git, panel, thumbnail, ui};

/// The largest request: a text file as JSON, where a line break takes two
/// bytes.
const MAX_BODY: usize = 2 * MAX_TEXT;

/// Headers of every answer: nothing is kept, guessed, framed or told on.
const HEADERS: [(header::HeaderName, &str); 6] = [
    (header::CACHE_CONTROL, "no-store"),
    (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    (header::X_FRAME_OPTIONS, "DENY"),
    (header::REFERRER_POLICY, "no-referrer"),
    (
        header::HeaderName::from_static("cross-origin-resource-policy"),
        "same-origin",
    ),
    (
        header::HeaderName::from_static("cross-origin-opener-policy"),
        "same-origin",
    ),
];

/// The panel's app.
pub(crate) fn app(panel: Arc<Panel>) -> Router {
    let api = Router::new()
        .route("/status", get(status))
        .route("/events", get(events))
        .route("/overview", get(overview))
        .route("/git", get(read_git))
        .route(
            "/files/{*path}",
            get(open_file).put(save_file).delete(delete_file),
        )
        .route("/thumbnail/{*path}", get(show_thumbnail))
        .route("/pages", post(new_page))
        .route("/edits", post(correct))
        .route("/check", post(check))
        .route("/preferences", put(prefer))
        .fallback(|| async { ApiError::new(StatusCode::NOT_FOUND, "unknown", "no such request") })
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .layer(from_fn_with_state(panel.clone(), only_the_interface));
    Router::new()
        .nest("/api/v1", api)
        .route("/assets/{*path}", get(ui::asset))
        .fallback(get(page))
        .layer(from_fn_with_state(panel.clone(), at_this_address))
        .with_state(panel)
}

/// Refuses requests that name another address, and puts [`HEADERS`] on
/// every answer.
async fn at_this_address(
    State(panel): State<Arc<Panel>>,
    request: Request,
    next: Next,
) -> Response {
    let mut response = match panel.access.check_host(request.headers()) {
        Ok(()) => next.run(request).await,
        Err(refusal) => ApiError::from(refusal).into_response(),
    };
    for (name, value) in HEADERS {
        response
            .headers_mut()
            .entry(name)
            .or_insert(HeaderValue::from_static(value));
    }
    response
}

/// Refuses requests to the API that are not the interface's own.
async fn only_the_interface(
    State(panel): State<Arc<Panel>>,
    request: Request,
    next: Next,
) -> Response {
    match panel.access.check(request.method(), request.headers()) {
        Ok(()) => next.run(request).await,
        Err(refusal) => ApiError::from(refusal).into_response(),
    }
}

#[derive(Deserialize)]
struct PageQuery {
    key: Option<String>,
}

/// The interface, at every address of its own. The link with the key starts
/// a session and goes on to the address without it.
async fn page(
    State(panel): State<Arc<Panel>>,
    Query(query): Query<PageQuery>,
    request: Request,
) -> Response {
    if let Some(key) = query.key {
        return match panel.access.start(&key) {
            Some(cookie) => (
                StatusCode::SEE_OTHER,
                [
                    (header::SET_COOKIE, cookie),
                    (header::LOCATION, "/".to_owned()),
                ],
            )
                .into_response(),
            None => ui::locked(),
        };
    }
    match panel.access.session(request.headers()) {
        Some(token) => ui::page(&panel, &token, request.headers()),
        None => ui::locked(),
    }
}

async fn status(State(panel): State<Arc<Panel>>) -> Response {
    Json(serde_json::json!({
        "typeset": env!("CARGO_PKG_VERSION"),
        "typst": typeset_typst::TYPST_VERSION,
        "site_url": panel.site_url,
        "build": panel.build(),
    }))
    .into_response()
}

async fn events(
    State(panel): State<Arc<Panel>>,
) -> Sse<impl tokio_stream::Stream<Item = Result<SseEvent, Infallible>>> {
    let news = BroadcastStream::new(panel.news.subscribe()).filter_map(Result::ok);
    let now = tokio_stream::iter([News::Build(panel.build())]);
    let stream = now.chain(news).map(|news| {
        let (name, data) = match news {
            News::Build(build) => ("build", serde_json::to_string(&*build)),
            News::Changed(paths) => ("changed", serde_json::to_string(&*paths)),
        };
        Ok(SseEvent::default()
            .event(name)
            .data(data.unwrap_or_default()))
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}

/// The last build and check as one object.
#[derive(Serialize)]
struct Found<'a> {
    #[serde(flatten)]
    overview: &'a Overview,
    checked: Option<&'a Checked>,
}

async fn overview(State(panel): State<Arc<Panel>>) -> Response {
    let Seen { overview, checked } = panel.seen();
    Json(overview.as_deref().map(|overview| Found {
        overview,
        checked: checked.as_ref(),
    }))
    .into_response()
}

async fn read_git(State(panel): State<Arc<Panel>>) -> Result<Response, ApiError> {
    let found = blocking(move || git::read(&panel.root))
        .await?
        .map_err(|message| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "git", message))?;
    Ok(Json(found).into_response())
}

async fn open_file(
    State(panel): State<Arc<Panel>>,
    Path(path): Path<String>,
) -> Result<Response, ApiError> {
    let path = SitePath::new(&path)?;
    let file = blocking(move || panel.files.read_text(&path)).await??;
    Ok(Json(file).into_response())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Save {
    text: String,
    /// The hash of the version it was made from; none for a new file.
    base: Option<String>,
}

async fn save_file(
    State(panel): State<Arc<Panel>>,
    Path(path): Path<String>,
    save: Result<Json<Save>, JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(save) = save?;
    let path = SitePath::new(&path)?;
    let hash = blocking(move || {
        panel
            .files
            .save_text(&path, &save.text, save.base.as_deref())
    })
    .await??;
    Ok(Json(serde_json::json!({ "hash": hash })).into_response())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Delete {
    base: String,
}

async fn delete_file(
    State(panel): State<Arc<Panel>>,
    Path(path): Path<String>,
    delete: Result<Json<Delete>, JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(delete) = delete?;
    let path = SitePath::new(&path)?;
    blocking(move || panel.files.delete(&path, &delete.base)).await??;
    Ok(Json(serde_json::json!({})).into_response())
}

async fn show_thumbnail(
    State(panel): State<Arc<Panel>>,
    Path(path): Path<String>,
) -> Result<Response, ApiError> {
    let path = SitePath::new(&path)?;
    blocking(move || thumbnail::answer(&panel, &path))
        .await?
        .map_err(ApiError::from)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewPage {
    title: String,
    /// Its file: `content/notes/new.typ`.
    path: String,
}

async fn new_page(
    State(panel): State<Arc<Panel>>,
    page: Result<Json<NewPage>, JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(page) = page?;
    let path = SitePath::new(&page.path)?;
    let below = page
        .path
        .strip_prefix("content/")
        .and_then(|path| path.strip_suffix(".typ"))
        .filter(|path| !path.is_empty() && !path.ends_with('/'))
        .map(std::path::PathBuf::from)
        .ok_or_else(|| {
            let message = "a page is a `.typ` file in `content/`";
            ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, "invalid", message)
        })?;
    let hash = blocking(move || {
        let now = panel::seconds();
        let source =
            typeset_site::new_page::source(&panel.root, &below, page.title.trim(), now, None)
                .map_err(|message| {
                    ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, "schema", message)
                })?;
        Ok::<_, ApiError>(panel.files.save_text(&path, &source, None)?)
    })
    .await??;
    Ok(Json(serde_json::json!({ "hash": hash })).into_response())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edits {
    edits: Vec<Edit>,
}

async fn correct(
    State(panel): State<Arc<Panel>>,
    edits: Result<Json<Edits>, JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(Edits { edits }) = edits?;
    let files = blocking(move || edits::make(&panel.files, &edits)).await??;
    Ok(Json(serde_json::json!({ "files": files })).into_response())
}

async fn check(State(panel): State<Arc<Panel>>) -> Result<Response, ApiError> {
    let (done, ended) = tokio::sync::oneshot::channel();
    let checking = panel.clone();
    panel.build_thread.run(move || {
        let windows = checking.check();
        let _ = done.send(());
        windows
    });
    ended.await.map_err(|_| {
        let message = "the site could not be checked";
        ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "failed", message)
    })?;
    Ok(Json(serde_json::json!({})).into_response())
}

async fn prefer(
    State(panel): State<Arc<Panel>>,
    preferences: Result<Json<Preferences>, JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(preferences) = preferences?;
    blocking(move || panel.preferences.set(preferences))
        .await?
        .map_err(|err| {
            let message = format!("cannot keep the preferences: {err}");
            ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "io", message)
        })?;
    Ok(Json(serde_json::json!({})).into_response())
}

/// Runs `f`, which waits for the disk, off the server's threads.
async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, ApiError> {
    tokio::task::spawn_blocking(f).await.map_err(|err| {
        let message = format!("the panel failed: {err}");
        ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "failed", message)
    })
}

/// An error answer.
#[derive(Debug)]
pub(crate) struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: String,
    /// More fields of the answer's `error`.
    more: serde_json::Map<String, serde_json::Value>,
}

impl ApiError {
    fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
            more: serde_json::Map::new(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut error = self.more;
        error.insert("code".into(), self.code.into());
        error.insert("message".into(), self.message.into());
        (self.status, Json(serde_json::json!({ "error": error }))).into_response()
    }
}

impl From<FileError> for ApiError {
    fn from(err: FileError) -> Self {
        let (status, code) = match &err {
            FileError::Closed(_) => (StatusCode::FORBIDDEN, "closed"),
            FileError::Missing(_) => (StatusCode::NOT_FOUND, "missing"),
            FileError::NotText(_) => (StatusCode::UNSUPPORTED_MEDIA_TYPE, "not_text"),
            FileError::NotPicture(_) => (StatusCode::UNSUPPORTED_MEDIA_TYPE, "not_picture"),
            FileError::TooLarge(_) => (StatusCode::PAYLOAD_TOO_LARGE, "too_large"),
            FileError::Conflict { .. } => (StatusCode::CONFLICT, "conflict"),
            FileError::Io { .. } => (StatusCode::INTERNAL_SERVER_ERROR, "io"),
        };
        let mut error = Self::new(status, code, err.to_string());
        if let FileError::Conflict { current } = err {
            let current = serde_json::to_value(current).unwrap_or_default();
            error.more.insert("current".into(), current);
        }
        error
    }
}

impl From<EditError> for ApiError {
    fn from(err: EditError) -> Self {
        match err {
            EditError::File(err) => err.into(),
            EditError::NotThere(_) => Self::new(StatusCode::CONFLICT, "not_there", err.to_string()),
        }
    }
}

impl From<Refusal> for ApiError {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::OtherHost => Self::new(
                StatusCode::MISDIRECTED_REQUEST,
                "other_host",
                "this is not the panel's address",
            ),
            Refusal::NoSession => Self::new(
                StatusCode::UNAUTHORIZED,
                "no_session",
                "open the link that `typeset admin` shows",
            ),
            Refusal::Forged => Self::new(
                StatusCode::FORBIDDEN,
                "forged",
                "the request does not come from the panel",
            ),
        }
    }
}

impl From<JsonRejection> for ApiError {
    fn from(rejection: JsonRejection) -> Self {
        let code = if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
            "too_large"
        } else {
            "invalid"
        };
        Self::new(rejection.status(), code, rejection.body_text())
    }
}
