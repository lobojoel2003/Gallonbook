// Gallonbook sync server
// Copyright (C) 2026 Joel Stain Lobo
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License as published by the
// Free Software Foundation, either version 3 of the License, or (at your
// option) any later version. See LICENSE in this directory.

//! HTTP API and storage. The server is a dumb, durable relay: it stores
//! events per book in arrival order and never interprets their bodies.

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use gallonbook_sync_proto::{
    ErrorBody, MAX_PULL_PAGE, MAX_PUSH_BATCH, PROTOCOL_VERSION, PullResponse, PushRequest,
    PushResponse, SeqEvent, ServerInfo, WireEvent, valid_book_id,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path as FsPath;
use std::sync::{Arc, Mutex};

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS tokens (
    id         TEXT PRIMARY KEY,
    book       TEXT NOT NULL,
    hash       TEXT NOT NULL UNIQUE,
    label      TEXT NOT NULL,
    created_at TEXT NOT NULL,
    last_used  TEXT,
    revoked    INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS events (
    seq         INTEGER PRIMARY KEY AUTOINCREMENT,
    book        TEXT NOT NULL,
    id          TEXT NOT NULL,
    hlc         TEXT NOT NULL,
    device      TEXT NOT NULL,
    body        TEXT NOT NULL,
    received_at TEXT NOT NULL,
    UNIQUE (book, id)
);
CREATE INDEX IF NOT EXISTS events_book_seq ON events(book, seq);
"#;

pub struct Db {
    conn: Connection,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TokenRow {
    pub id: String,
    pub book: String,
    pub label: String,
    pub created_at: String,
    pub last_used: Option<String>,
    pub revoked: bool,
}

pub fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

impl Db {
    pub fn open(path: &FsPath) -> anyhow::Result<Db> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.execute_batch(SCHEMA)?;
        Ok(Db { conn })
    }

    #[cfg(test)]
    pub fn open_in_memory() -> anyhow::Result<Db> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(SCHEMA)?;
        Ok(Db { conn })
    }

    /// Create a token for a book. The plain token is returned once and only
    /// its SHA-256 is stored.
    pub fn create_token(&self, book: &str, label: &str) -> anyhow::Result<(String, String)> {
        if !valid_book_id(book) {
            anyhow::bail!("book id may use lowercase letters, digits, - and _ (max 64)");
        }
        let id = uuid::Uuid::new_v4().simple().to_string()[..12].to_string();
        let secret = format!(
            "gbs_{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        self.insert_token(&id, book, label, &secret)?;
        Ok((id, secret))
    }

    pub fn insert_token(
        &self,
        id: &str,
        book: &str,
        label: &str,
        secret: &str,
    ) -> anyhow::Result<()> {
        if secret.len() < 16 {
            anyhow::bail!("tokens must be at least 16 characters");
        }
        self.conn.execute(
            "INSERT INTO tokens(id, book, hash, label, created_at) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(hash) DO NOTHING",
            params![id, book, hash_token(secret), label, now()],
        )?;
        Ok(())
    }

    pub fn list_tokens(&self) -> anyhow::Result<Vec<TokenRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, book, label, created_at, last_used, revoked FROM tokens ORDER BY book, created_at",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(TokenRow {
                id: r.get(0)?,
                book: r.get(1)?,
                label: r.get(2)?,
                created_at: r.get(3)?,
                last_used: r.get(4)?,
                revoked: r.get::<_, i64>(5)? != 0,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn revoke_token(&self, id: &str) -> anyhow::Result<bool> {
        Ok(self
            .conn
            .execute("UPDATE tokens SET revoked = 1 WHERE id = ?1", params![id])?
            > 0)
    }

    /// The book a token grants access to, if it is valid.
    fn token_book(&self, token: &str) -> rusqlite::Result<Option<String>> {
        let hash = hash_token(token);
        let book: Option<String> = self
            .conn
            .query_row(
                "SELECT book FROM tokens WHERE hash = ?1 AND revoked = 0",
                params![hash],
                |r| r.get(0),
            )
            .optional()?;
        if book.is_some() {
            self.conn.execute(
                "UPDATE tokens SET last_used = ?2 WHERE hash = ?1",
                params![hash, now()],
            )?;
        }
        Ok(book)
    }

    fn head(&self, book: &str) -> rusqlite::Result<i64> {
        self.conn.query_row(
            "SELECT COALESCE(MAX(seq), 0) FROM events WHERE book = ?1",
            params![book],
            |r| r.get(0),
        )
    }

    pub fn push(&mut self, book: &str, events: &[WireEvent]) -> rusqlite::Result<PushResponse> {
        let tx = self.conn.transaction()?;
        let mut accepted = 0;
        {
            let mut stmt = tx.prepare(
                "INSERT OR IGNORE INTO events(book, id, hlc, device, body, received_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            let at = now();
            for e in events {
                accepted +=
                    stmt.execute(params![book, e.id, e.hlc, e.device, e.body.to_string(), at])?;
            }
        }
        tx.commit()?;
        Ok(PushResponse {
            accepted,
            duplicates: events.len() - accepted,
            head: self.head(book)?,
        })
    }

    pub fn pull(&self, book: &str, after: i64, limit: usize) -> rusqlite::Result<PullResponse> {
        let limit = limit.clamp(1, MAX_PULL_PAGE);
        let mut stmt = self.conn.prepare(
            "SELECT seq, id, hlc, device, body FROM events
             WHERE book = ?1 AND seq > ?2 ORDER BY seq LIMIT ?3",
        )?;
        let rows = stmt.query_map(params![book, after, (limit + 1) as i64], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?;
        let mut events = Vec::new();
        for row in rows {
            let (seq, id, hlc, device, body) = row?;
            events.push(SeqEvent {
                seq,
                event: WireEvent {
                    id,
                    hlc,
                    device,
                    body: serde_json::from_str(&body).unwrap_or(serde_json::Value::Null),
                },
            });
        }
        let more = events.len() > limit;
        events.truncate(limit);
        Ok(PullResponse {
            events,
            head: self.head(book)?,
            more,
        })
    }

    pub fn stats(&self) -> rusqlite::Result<Vec<(String, i64, i64)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT book, COUNT(*), MAX(seq) FROM events GROUP BY book ORDER BY book")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        rows.collect()
    }
}

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Mutex<Db>>,
    pub version: String,
    pub build: String,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/v1/info", get(info))
        .route("/v1/books/{book}/events", get(pull).post(push))
        .layer(tower_http::limit::RequestBodyLimitLayer::new(
            16 * 1024 * 1024,
        ))
        .layer(tower_http::trace::TraceLayer::new_for_http())
        .with_state(state)
}

fn err(status: StatusCode, msg: impl Into<String>) -> Response {
    (status, Json(ErrorBody { error: msg.into() })).into_response()
}

async fn info(State(s): State<AppState>) -> Json<ServerInfo> {
    Json(ServerInfo {
        name: "gallonbook-sync".into(),
        version: s.version.clone(),
        build: s.build.clone(),
        protocol: PROTOCOL_VERSION,
    })
}

/// Check the bearer token against the book in the path.
async fn authorize(state: &AppState, headers: &HeaderMap, book: &str) -> Result<(), Response> {
    if !valid_book_id(book) {
        return Err(err(StatusCode::BAD_REQUEST, "invalid book id"));
    }
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    if token.is_empty() {
        return Err(err(StatusCode::UNAUTHORIZED, "missing bearer token"));
    }
    let db = state.db.clone();
    let granted = tokio::task::spawn_blocking(move || {
        db.lock()
            .unwrap_or_else(|p| p.into_inner())
            .token_book(&token)
    })
    .await
    .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    match granted {
        None => Err(err(StatusCode::UNAUTHORIZED, "unknown or revoked token")),
        Some(b) if b != book => Err(err(StatusCode::FORBIDDEN, "token is for a different book")),
        Some(_) => Ok(()),
    }
}

async fn push(
    State(state): State<AppState>,
    Path(book): Path<String>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    if let Err(r) = authorize(&state, &headers, &book).await {
        return r;
    }
    let req: PushRequest = match serde_json::from_slice(&body) {
        Ok(r) => r,
        Err(e) => return err(StatusCode::BAD_REQUEST, format!("invalid push body: {e}")),
    };
    if req.events.len() > MAX_PUSH_BATCH {
        return err(
            StatusCode::PAYLOAD_TOO_LARGE,
            format!("push at most {MAX_PUSH_BATCH} events at a time"),
        );
    }
    for e in &req.events {
        if e.id.is_empty()
            || e.id.len() > 64
            || e.hlc.is_empty()
            || e.hlc.len() > 128
            || e.device.len() > 64
            || !e.body.is_object()
        {
            return err(StatusCode::BAD_REQUEST, format!("malformed event {}", e.id));
        }
    }
    let db = state.db.clone();
    let result = tokio::task::spawn_blocking(move || {
        db.lock()
            .unwrap_or_else(|p| p.into_inner())
            .push(&book, &req.events)
    })
    .await;
    match result {
        Ok(Ok(r)) => Json(r).into_response(),
        Ok(Err(e)) => err(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

#[derive(Deserialize)]
struct PullQuery {
    #[serde(default)]
    after: i64,
    #[serde(default = "default_limit")]
    limit: usize,
}

fn default_limit() -> usize {
    MAX_PULL_PAGE
}

async fn pull(
    State(state): State<AppState>,
    Path(book): Path<String>,
    headers: HeaderMap,
    Query(q): Query<PullQuery>,
) -> Response {
    if let Err(r) = authorize(&state, &headers, &book).await {
        return r;
    }
    let db = state.db.clone();
    let result = tokio::task::spawn_blocking(move || {
        db.lock()
            .unwrap_or_else(|p| p.into_inner())
            .pull(&book, q.after.max(0), q.limit)
    })
    .await;
    match result {
        Ok(Ok(r)) => Json(r).into_response(),
        Ok(Err(e)) => err(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use serde_json::json;
    use tower::ServiceExt;

    fn setup() -> (Router, String) {
        let db = Db::open_in_memory().unwrap();
        let (_, token) = db.create_token("hillside", "cellar tablet").unwrap();
        db.insert_token("other", "elsewhere", "x", "another-token-0123456789")
            .unwrap();
        let state = AppState {
            db: Arc::new(Mutex::new(db)),
            version: "test".into(),
            build: "0".into(),
        };
        (router(state), token)
    }

    fn ev(id: &str) -> WireEvent {
        WireEvent {
            id: id.into(),
            hlc: format!("000000000000001-000000-{id}"),
            device: "dev".into(),
            body: json!({"type": "winery_updated", "data": {}}),
        }
    }

    async fn send(app: &Router, req: Request<Body>) -> (StatusCode, serde_json::Value) {
        let resp = app.clone().oneshot(req).await.unwrap();
        let status = resp.status();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
        )
    }

    fn push_req(token: &str, book: &str, events: Vec<WireEvent>) -> Request<Body> {
        Request::post(format!("/v1/books/{book}/events"))
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::to_vec(&PushRequest { events }).unwrap(),
            ))
            .unwrap()
    }

    #[tokio::test]
    async fn push_is_idempotent_and_pull_pages() {
        let (app, token) = setup();
        let (s, v) = send(&app, push_req(&token, "hillside", vec![ev("a"), ev("b")])).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(v["accepted"], 2);
        let (_, v) = send(&app, push_req(&token, "hillside", vec![ev("b"), ev("c")])).await;
        assert_eq!(v["accepted"], 1);
        assert_eq!(v["duplicates"], 1);

        let get = |after: i64, limit: usize| {
            Request::get(format!(
                "/v1/books/hillside/events?after={after}&limit={limit}"
            ))
            .header("authorization", format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap()
        };
        let (s, v) = send(&app, get(0, 2)).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(v["events"].as_array().unwrap().len(), 2);
        assert_eq!(v["more"], true);
        let last = v["events"][1]["seq"].as_i64().unwrap();
        let (_, v) = send(&app, get(last, 2)).await;
        assert_eq!(v["events"].as_array().unwrap().len(), 1);
        assert_eq!(v["events"][0]["id"], "c");
        assert_eq!(v["more"], false);
    }

    #[tokio::test]
    async fn auth_rules() {
        let (app, token) = setup();
        let no_auth = Request::get("/v1/books/hillside/events")
            .body(Body::empty())
            .unwrap();
        assert_eq!(send(&app, no_auth).await.0, StatusCode::UNAUTHORIZED);
        let (s, _) = send(
            &app,
            push_req("wrong-token-wrong-token", "hillside", vec![ev("a")]),
        )
        .await;
        assert_eq!(s, StatusCode::UNAUTHORIZED);
        let (s, _) = send(&app, push_req(&token, "elsewhere", vec![ev("a")])).await;
        assert_eq!(s, StatusCode::FORBIDDEN);
        let (s, _) = send(&app, push_req(&token, "Bad..Book", vec![ev("a")])).await;
        assert_eq!(s, StatusCode::BAD_REQUEST);
        let mut bad = ev("x");
        bad.body = json!("not an object");
        let (s, _) = send(&app, push_req(&token, "hillside", vec![bad])).await;
        assert_eq!(s, StatusCode::BAD_REQUEST);
        let (s, v) = send(&app, Request::get("/v1/info").body(Body::empty()).unwrap()).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(v["protocol"], PROTOCOL_VERSION);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn two_devices_converge() {
        use gallonbook_core::report::Period;
        use gallonbook_core::{Book, sync};

        let db = Db::open_in_memory().unwrap();
        let (_, token) = db.create_token("demo", "test").unwrap();
        let state = AppState {
            db: Arc::new(Mutex::new(db)),
            version: "test".into(),
            build: "0".into(),
        };
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, router(state)).await.unwrap() });

        tokio::task::spawn_blocking(move || {
            let cfg = sync::SyncConfig {
                url: url.clone(),
                book: "demo".into(),
                token: token.clone(),
            };
            let mut office = Book::open_in_memory().unwrap();
            gallonbook_core::demo::seed_for(&mut office, 2026).unwrap();
            sync::configure(&office, &cfg).unwrap();
            let r = sync::run(&mut office).unwrap();
            assert!(r.pushed > 50);
            assert_eq!(r.pulled, 0);

            let mut tablet = Book::open_in_memory().unwrap();
            sync::configure(&tablet, &cfg).unwrap();
            let r = sync::run(&mut tablet).unwrap();
            assert_eq!(r.pulled, office.event_count().unwrap().0 as usize);

            let period = Period::parse("2026").unwrap();
            let snap =
                |b: &Book| serde_json::to_string(&b.report(&period).unwrap().snapshot()).unwrap();
            assert_eq!(snap(&office), snap(&tablet));

            // A gauge logged on the tablet reaches the office.
            let t3 = tablet
                .vessels()
                .unwrap()
                .into_iter()
                .find(|v| v.code == "T3")
                .unwrap();
            let intent = serde_json::from_value(serde_json::json!({
                "kind": "gauge", "date": "2026-12-05", "vessel_id": t3.id, "measured_gallons": 197
            }))
            .unwrap();
            tablet.record(intent).unwrap();
            assert_eq!(sync::run(&mut tablet).unwrap().pushed, 1);
            assert_eq!(sync::run(&mut office).unwrap().pulled, 1);
            assert_eq!(snap(&office), snap(&tablet));
            assert_eq!(sync::status(&office).unwrap().pending, 0);
        })
        .await
        .unwrap();
    }

    #[test]
    fn revoke() {
        let db = Db::open_in_memory().unwrap();
        let (id, token) = db.create_token("b", "l").unwrap();
        assert_eq!(db.token_book(&token).unwrap().as_deref(), Some("b"));
        assert!(db.revoke_token(&id).unwrap());
        assert_eq!(db.token_book(&token).unwrap(), None);
        assert_eq!(db.list_tokens().unwrap().len(), 1);
    }
}
