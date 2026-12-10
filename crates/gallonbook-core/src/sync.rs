//! Client side of the optional self-hosted sync server. Pushes local events,
//! pulls everyone else's, and rebuilds the ledger when anything new arrives.

use crate::error::{Error, Result};
use crate::model::Event;
use crate::store::Book;
use chrono::Utc;
use gallonbook_sync_proto::{
    MAX_PUSH_BATCH, PROTOCOL_VERSION, PullResponse, PushRequest, PushResponse, ServerInfo,
    WireEvent, valid_book_id,
};
use serde::{Deserialize, Serialize};

const KEY_URL: &str = "sync.url";
const KEY_BOOK: &str = "sync.book";
const KEY_TOKEN: &str = "sync.token";
const KEY_CURSOR: &str = "sync.cursor";
const KEY_LAST: &str = "sync.last_sync";
const KEY_ERROR: &str = "sync.last_error";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SyncConfig {
    pub url: String,
    pub book: String,
    /// Write-only through the API; never returned.
    #[serde(default, skip_serializing)]
    pub token: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct SyncStatus {
    pub configured: bool,
    pub url: String,
    pub book: String,
    pub has_token: bool,
    pub last_sync: Option<String>,
    pub last_error: Option<String>,
    pub pending: i64,
    pub cursor: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct SyncResult {
    pub pushed: usize,
    pub pulled: usize,
    pub head: i64,
}

pub fn status(book: &Book) -> Result<SyncStatus> {
    let url = book.meta(KEY_URL)?.unwrap_or_default();
    let b = book.meta(KEY_BOOK)?.unwrap_or_default();
    let has_token = book.meta(KEY_TOKEN)?.is_some_and(|t| !t.is_empty());
    let (_, pending) = book.event_count()?;
    Ok(SyncStatus {
        configured: !url.is_empty() && !b.is_empty() && has_token,
        url,
        book: b,
        has_token,
        last_sync: book.meta(KEY_LAST)?,
        last_error: book.meta(KEY_ERROR)?,
        pending,
        cursor: book
            .meta(KEY_CURSOR)?
            .and_then(|c| c.parse().ok())
            .unwrap_or(0),
    })
}

pub fn configure(book: &Book, cfg: &SyncConfig) -> Result<SyncStatus> {
    let url = cfg.url.trim().trim_end_matches('/').to_string();
    if url.is_empty() {
        // Turning sync off.
        for k in [KEY_URL, KEY_BOOK, KEY_TOKEN, KEY_ERROR] {
            book.set_meta(k, None)?;
        }
        return status(book);
    }
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err(Error::Invalid(
            "server URL must start with http:// or https://".into(),
        ));
    }
    if !valid_book_id(cfg.book.trim()) {
        return Err(Error::Invalid(
            "book id may use lowercase letters, digits, - and _ (max 64)".into(),
        ));
    }
    let previous = (book.meta(KEY_URL)?, book.meta(KEY_BOOK)?);
    book.set_meta(KEY_URL, Some(&url))?;
    book.set_meta(KEY_BOOK, Some(cfg.book.trim()))?;
    if !cfg.token.trim().is_empty() {
        book.set_meta(KEY_TOKEN, Some(cfg.token.trim()))?;
    }
    if previous != (Some(url.clone()), Some(cfg.book.trim().to_string())) {
        // A different server or book: start the cursor over and resend
        // everything (pushes are idempotent).
        book.set_meta(KEY_CURSOR, Some("0"))?;
        book.conn.execute("UPDATE events SET pushed = 0", [])?;
    }
    status(book)
}

#[cfg(feature = "sync")]
fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(30)))
        .http_status_as_error(false)
        .build()
        .into()
}

#[cfg(feature = "sync")]
fn check(resp: &mut ureq::http::Response<ureq::Body>) -> Result<()> {
    let status = resp.status().as_u16();
    if status >= 400 {
        let body = resp.body_mut().read_to_string().unwrap_or_default();
        let msg = serde_json::from_str::<gallonbook_sync_proto::ErrorBody>(&body)
            .map(|e| e.error)
            .unwrap_or(body);
        return Err(Error::Sync(match status {
            401 | 403 => format!("the server refused the token ({status}): {msg}"),
            _ => format!("server returned {status}: {msg}"),
        }));
    }
    Ok(())
}

#[cfg(feature = "sync")]
pub fn server_info(url: &str) -> Result<ServerInfo> {
    let mut resp = agent()
        .get(&format!("{}/v1/info", url.trim_end_matches('/')))
        .call()
        .map_err(|e| Error::Sync(e.to_string()))?;
    check(&mut resp)?;
    resp.body_mut()
        .read_json::<ServerInfo>()
        .map_err(|e| Error::Sync(e.to_string()))
}

/// Push local events, then pull until caught up.
#[cfg(feature = "sync")]
pub fn run(book: &mut Book) -> Result<SyncResult> {
    let result = run_inner(book);
    match &result {
        Ok(_) => {
            book.set_meta(KEY_LAST, Some(&Utc::now().to_rfc3339()))?;
            book.set_meta(KEY_ERROR, None)?;
        }
        Err(e) => {
            book.set_meta(KEY_ERROR, Some(&e.to_string()))?;
        }
    }
    result
}

#[cfg(feature = "sync")]
fn run_inner(book: &mut Book) -> Result<SyncResult> {
    let st = status(book)?;
    if !st.configured {
        return Err(Error::Sync("sync is not configured".into()));
    }
    let token = book.meta(KEY_TOKEN)?.unwrap_or_default();
    let base = format!("{}/v1/books/{}/events", st.url, st.book);
    let auth = format!("Bearer {token}");
    let agent = agent();

    let info = server_info(&st.url)?;
    if info.protocol != PROTOCOL_VERSION {
        return Err(Error::Sync(format!(
            "server speaks protocol {}, this app speaks {PROTOCOL_VERSION}",
            info.protocol
        )));
    }

    let mut pushed = 0;
    loop {
        let batch = book.unpushed_events(MAX_PUSH_BATCH)?;
        if batch.is_empty() {
            break;
        }
        let max_seq = batch.last().map(|(s, _)| *s).unwrap_or(0);
        let ids: Vec<String> = batch.iter().map(|(_, e)| e.id.clone()).collect();
        let req = PushRequest {
            events: batch
                .into_iter()
                .map(|(_, e)| to_wire(&e))
                .collect::<Result<_>>()?,
        };
        let mut resp = agent
            .post(&base)
            .header("Authorization", &auth)
            .send_json(&req)
            .map_err(|e| Error::Sync(e.to_string()))?;
        check(&mut resp)?;
        let pr: PushResponse = resp
            .body_mut()
            .read_json()
            .map_err(|e| Error::Sync(e.to_string()))?;
        let _ = pr;
        book.mark_pushed(max_seq, &ids)?;
        pushed += ids.len();
    }

    let mut cursor = st.cursor;
    let mut incoming: Vec<Event> = Vec::new();
    let mut head;
    loop {
        let mut resp = agent
            .get(&format!("{base}?after={cursor}&limit=1000"))
            .header("Authorization", &auth)
            .call()
            .map_err(|e| Error::Sync(e.to_string()))?;
        check(&mut resp)?;
        let page: PullResponse = resp
            .body_mut()
            .read_json()
            .map_err(|e| Error::Sync(e.to_string()))?;
        head = page.head;
        for se in page.events {
            cursor = cursor.max(se.seq);
            if se.event.device != book.device_id() {
                incoming.push(from_wire(se.event)?);
            }
        }
        if !page.more {
            break;
        }
    }
    let pulled = book.ingest(&incoming)?;
    book.set_meta(KEY_CURSOR, Some(&cursor.to_string()))?;
    Ok(SyncResult {
        pushed,
        pulled,
        head,
    })
}

#[cfg(not(feature = "sync"))]
pub fn server_info(_url: &str) -> Result<ServerInfo> {
    Err(Error::Sync("this build has no sync client".into()))
}

#[cfg(not(feature = "sync"))]
pub fn run(_book: &mut Book) -> Result<SyncResult> {
    Err(Error::Sync("this build has no sync client".into()))
}

pub fn to_wire(e: &Event) -> Result<WireEvent> {
    Ok(WireEvent {
        id: e.id.clone(),
        hlc: e.hlc.clone(),
        device: e.device.clone(),
        body: serde_json::to_value(&e.body)?,
    })
}

pub fn from_wire(w: WireEvent) -> Result<Event> {
    Ok(Event {
        id: w.id,
        hlc: w.hlc,
        device: w.device,
        body: serde_json::from_value(w.body)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::EventBody;

    #[test]
    fn filing_events_survive_the_wire() {
        let mut book = Book::open_in_memory().unwrap();
        crate::demo::seed_for(&mut book, 2026).unwrap();
        let events = book.events_after(0, 10_000).unwrap();
        let filing = events
            .iter()
            .find(|(_, e)| matches!(e.body, EventBody::ReportFiled(_)))
            .unwrap();
        let wire = to_wire(&filing.1).unwrap();
        let json = serde_json::to_string(&wire).unwrap();
        let back = from_wire(serde_json::from_str(&json).unwrap()).unwrap();
        assert_eq!(back, filing.1);
    }

    #[test]
    fn configure_validates() {
        let book = Book::open_in_memory().unwrap();
        let bad = SyncConfig {
            url: "ftp://x".into(),
            book: "b".into(),
            token: "t".into(),
        };
        assert!(configure(&book, &bad).is_err());
        let bad = SyncConfig {
            url: "https://x".into(),
            book: "Bad Book".into(),
            token: "t".into(),
        };
        assert!(configure(&book, &bad).is_err());
        let ok = SyncConfig {
            url: "https://sync.example/".into(),
            book: "cellar".into(),
            token: "tok".into(),
        };
        let st = configure(&book, &ok).unwrap();
        assert!(st.configured);
        assert_eq!(st.url, "https://sync.example");
        let off = configure(&book, &SyncConfig::default()).unwrap();
        assert!(!off.configured);
    }
}
