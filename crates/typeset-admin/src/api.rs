//! The panel's addresses: the interface and its JSON API, `/api/v1/`.
//!
//! | Request | Answer |
//! |---|---|
//! | `GET status` | the versions, where the site is served, the last build |
//! | `GET events` | Server-Sent Events: `build` (a build's status), `changed` (paths) |
//! | `GET files/<path>` | a text file: `path`, `text`, `hash` |
//! | `PUT files/<path>` | saves `text` over the version `base` (a new file without it): `hash` |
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
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use tokio_stream::StreamExt;
use tokio_stream::wrappers::BroadcastStream;

use crate::access::Refusal;
use crate::files::{FileError, MAX_TEXT, SitePath};
use crate::panel::{News, Panel};
use crate::ui;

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
        .route("/files/{*path}", get(open_file).put(save_file))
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
        Some(token) => ui::page(&panel, &token),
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
