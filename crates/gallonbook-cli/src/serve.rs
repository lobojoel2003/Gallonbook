//! `gallonbook serve`: the same JSON API the desktop app uses, over HTTP,
//! plus the web UI, so a tablet on the cellar Wi-Fi can log entries.

use anyhow::{Result, bail};
use axum::Router;
use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use gallonbook_core::report::Period;
use gallonbook_core::{Book, Error, api, build_info, pdf};
use serde::Deserialize;
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct AppState {
    book: Arc<Mutex<Book>>,
    token: Option<Arc<str>>,
    ui: Option<PathBuf>,
}

#[cfg(feature = "embed-ui")]
#[derive(rust_embed::RustEmbed)]
#[folder = "../../dist"]
struct Embedded;

pub fn router(book: Book, token: Option<String>, ui: Option<PathBuf>) -> Router {
    let state = AppState {
        book: Arc::new(Mutex::new(book)),
        token: token.filter(|t| !t.is_empty()).map(Arc::from),
        ui,
    };
    Router::new()
        .route("/api/health", get(health))
        .route("/api/call/{method}", post(call))
        .route("/api/report.pdf", get(report_pdf))
        .fallback(get(static_file))
        .layer(tower_http::limit::RequestBodyLimitLayer::new(
            4 * 1024 * 1024,
        ))
        .with_state(state)
}

pub fn run(book: Book, listen: &str, token: Option<String>, ui: Option<PathBuf>) -> Result<()> {
    let addr: SocketAddr = listen.parse()?;
    if !addr.ip().is_loopback() && token.as_deref().unwrap_or("").len() < 12 {
        bail!(
            "listening on {addr} exposes the book to the network; pass --token with at least 12 characters (or GALLONBOOK_TOKEN)"
        );
    }
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let has_ui = ui.is_some() || cfg!(feature = "embed-ui");
    let app = router(book, token.clone(), ui);
    let rt = tokio::runtime::Runtime::new()?;
    rt.block_on(async move {
        let listener = tokio::net::TcpListener::bind(addr).await?;
        println!(
            "Gallonbook {} serving on http://{addr}",
            build_info::get().version
        );
        if !has_ui {
            println!("(API only: this build has no embedded UI; pass --ui dist)");
        }
        if token.is_some() {
            println!("Token required: open http://{addr}/#token=<your token> once on each tablet");
        }
        axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = tokio::signal::ctrl_c().await;
            })
            .await?;
        Ok(())
    })
}

fn authorized(state: &AppState, headers: &HeaderMap, query_token: Option<&str>) -> bool {
    let Some(expected) = &state.token else {
        return true;
    };
    let from_header = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));
    let given = from_header.or(query_token).unwrap_or("");
    constant_time_eq(given.as_bytes(), expected.as_bytes())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn error_status(e: &Error) -> StatusCode {
    match e {
        Error::Invalid(_) => StatusCode::UNPROCESSABLE_ENTITY,
        Error::NotFound(_) => StatusCode::NOT_FOUND,
        Error::Json(_) => StatusCode::BAD_REQUEST,
        Error::Sync(_) => StatusCode::BAD_GATEWAY,
        Error::Db(_) | Error::Io(_) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

fn json_response(status: StatusCode, v: Value) -> Response {
    (status, axum::Json(v)).into_response()
}

async fn health() -> Response {
    json_response(
        StatusCode::OK,
        json!({"ok": true, "version": build_info::long_version()}),
    )
}

async fn call(
    State(state): State<AppState>,
    Path(method): Path<String>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    if !authorized(&state, &headers, None) {
        return json_response(
            StatusCode::UNAUTHORIZED,
            json!({"error": "missing or wrong token", "code": "unauthorized"}),
        );
    }
    // Writing a PDF to the server's disk is a desktop-only operation.
    if method == "report.pdf_save" {
        return json_response(
            StatusCode::FORBIDDEN,
            json!({"error": "not available over HTTP", "code": "forbidden"}),
        );
    }
    let params: Value = if body.is_empty() {
        Value::Null
    } else {
        match serde_json::from_slice(&body) {
            Ok(v) => v,
            Err(e) => {
                return json_response(
                    StatusCode::BAD_REQUEST,
                    json!({"error": format!("invalid JSON: {e}"), "code": "bad_request"}),
                );
            }
        }
    };
    let book = state.book.clone();
    let result = tokio::task::spawn_blocking(move || {
        let mut book = book.lock().unwrap_or_else(|p| p.into_inner());
        api::call(&mut book, &method, params)
    })
    .await;
    match result {
        Ok(Ok(v)) => json_response(StatusCode::OK, v),
        Ok(Err(e)) => json_response(error_status(&e), api::error_json(&e)),
        Err(e) => json_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            json!({"error": e.to_string(), "code": "internal"}),
        ),
    }
}

#[derive(Deserialize)]
struct PdfQuery {
    period: Option<String>,
    token: Option<String>,
}

async fn report_pdf(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<PdfQuery>,
) -> Response {
    if !authorized(&state, &headers, q.token.as_deref()) {
        return json_response(
            StatusCode::UNAUTHORIZED,
            json!({"error": "missing or wrong token", "code": "unauthorized"}),
        );
    }
    let book = state.book.clone();
    let result = tokio::task::spawn_blocking(move || -> Result<(String, Vec<u8>), Error> {
        let book = book.lock().unwrap_or_else(|p| p.into_inner());
        let period = match q.period {
            Some(p) => Period::parse(&p)?,
            None => Period::containing(
                chrono::Local::now().date_naive(),
                book.winery()?.report_frequency,
            ),
        };
        let report = book.report(&period)?;
        Ok((api::pdf_filename(&report), pdf::render(&report)))
    })
    .await;
    match result {
        Ok(Ok((name, bytes))) => Response::builder()
            .header(header::CONTENT_TYPE, "application/pdf")
            .header(
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{name}\""),
            )
            .body(Body::from(bytes))
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
        Ok(Err(e)) => json_response(error_status(&e), api::error_json(&e)),
        Err(e) => json_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            json!({"error": e.to_string()}),
        ),
    }
}

fn file_response(path: &str, bytes: Vec<u8>) -> Response {
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    let cache = if path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    let mut resp = Response::new(Body::from(bytes));
    if let Ok(v) = HeaderValue::from_str(mime.as_ref()) {
        resp.headers_mut().insert(header::CONTENT_TYPE, v);
    }
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    resp.headers_mut().insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    resp
}

fn read_ui(state: &AppState, path: &str) -> Option<Vec<u8>> {
    if path.split('/').any(|seg| seg == ".." || seg.contains('\\')) {
        return None;
    }
    if let Some(dir) = &state.ui {
        let p = dir.join(path);
        if p.is_file() {
            return std::fs::read(p).ok();
        }
        return None;
    }
    #[cfg(feature = "embed-ui")]
    {
        return Embedded::get(path).map(|f| f.data.into_owned());
    }
    #[allow(unreachable_code)]
    None
}

async fn static_file(State(state): State<AppState>, uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    if let Some(bytes) = read_ui(&state, path) {
        return file_response(path, bytes);
    }
    // Single-page app: unknown routes get index.html.
    if !path.starts_with("api/")
        && !path.contains('.')
        && let Some(bytes) = read_ui(&state, "index.html")
    {
        return file_response("index.html", bytes);
    }
    if path == "index.html" {
        return (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
            "<!doctype html><title>Gallonbook</title><p>The Gallonbook API is running. This build has no bundled UI; start it with <code>--ui dist</code>.</p>",
        )
            .into_response();
    }
    StatusCode::NOT_FOUND.into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::Request;
    use tower::ServiceExt;

    fn app(token: Option<&str>) -> Router {
        let mut book = Book::open_in_memory().unwrap();
        gallonbook_core::demo::seed_for(&mut book, 2026).unwrap();
        router(book, token.map(str::to_string), None)
    }

    async fn body_json(resp: Response) -> Value {
        let bytes = axum::body::to_bytes(resp.into_body(), 10 << 20)
            .await
            .unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    #[tokio::test]
    async fn call_and_errors() {
        let app = app(None);
        let resp = app
            .clone()
            .oneshot(
                Request::post("/api/call/report.get")
                    .body(Body::from(r#"{"period":"2026"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(body_json(resp).await["period"]["key"], "2026");

        let resp = app
            .clone()
            .oneshot(Request::post("/api/call/nope").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);

        let resp = app
            .clone()
            .oneshot(
                Request::post("/api/call/report.pdf_save")
                    .body(Body::from(r#"{"period":"2026","path":"/tmp/x.pdf"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);

        let resp = app
            .oneshot(
                Request::get("/api/report.pdf?period=2026")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(resp.headers()[header::CONTENT_TYPE], "application/pdf");
    }

    #[tokio::test]
    async fn token_is_enforced() {
        let app = app(Some("s3cret-token-123"));
        let resp = app
            .clone()
            .oneshot(
                Request::post("/api/call/app.info")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
        let resp = app
            .oneshot(
                Request::post("/api/call/app.info")
                    .header("authorization", "Bearer s3cret-token-123")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn static_files_are_jailed() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("index.html"), "<p>ui</p>").unwrap();
        let mut book = Book::open_in_memory().unwrap();
        gallonbook_core::demo::seed_for(&mut book, 2026).unwrap();
        let app = router(book, None, Some(dir.path().to_path_buf()));
        let resp = app
            .clone()
            .oneshot(Request::get("/lots/abc").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let resp = app
            .oneshot(Request::get("/../Cargo.toml").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_ne!(resp.status(), StatusCode::OK);
    }
}
