//! Wire format for Gallonbook's optional self-hosted sync.
//!
//! Every change in a Gallonbook book is an immutable event with a globally
//! unique id and a hybrid-logical-clock timestamp. Sync is therefore a plain
//! exchange of events: clients push the events they created and pull the ones
//! they have not seen. The server never interprets event bodies; it stores them
//! in arrival order and hands out a monotonically increasing sequence number
//! (`seq`) that clients use as a cursor.
//!
//! ```text
//! POST /v1/books/{book}/events          PushRequest  -> PushResponse
//! GET  /v1/books/{book}/events?after=N  -> PullResponse
//! GET  /v1/info                         -> ServerInfo
//! ```
//!
//! Requests to `/v1/books/...` carry `Authorization: Bearer <token>`.

use serde::{Deserialize, Serialize};

/// Bumped when the wire format changes incompatibly.
pub const PROTOCOL_VERSION: u32 = 1;

/// Largest batch a client may push in one request.
pub const MAX_PUSH_BATCH: usize = 1000;

/// Largest page the server returns from a pull.
pub const MAX_PULL_PAGE: usize = 1000;

/// One event as it travels between devices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WireEvent {
    /// Globally unique event id (UUID v7).
    pub id: String,
    /// Hybrid logical clock stamp; sorts lexicographically.
    pub hlc: String,
    /// Device that created the event.
    pub device: String,
    /// Opaque event body (the client's tagged event JSON).
    pub body: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PushRequest {
    pub events: Vec<WireEvent>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PushResponse {
    /// Events stored for the first time.
    pub accepted: usize,
    /// Events the server already had (same id); pushes are idempotent.
    pub duplicates: usize,
    /// Highest sequence number in the book after the push.
    pub head: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeqEvent {
    pub seq: i64,
    #[serde(flatten)]
    pub event: WireEvent,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PullResponse {
    pub events: Vec<SeqEvent>,
    /// Highest sequence number in the book.
    pub head: i64,
    /// True when more events remain after this page.
    pub more: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServerInfo {
    pub name: String,
    pub version: String,
    pub build: String,
    pub protocol: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ErrorBody {
    pub error: String,
}

/// Book ids are short slugs so they are safe in URLs and file names.
pub fn valid_book_id(book: &str) -> bool {
    !book.is_empty()
        && book.len() <= 64
        && book
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seq_event_flattens() {
        let e = SeqEvent {
            seq: 7,
            event: WireEvent {
                id: "e1".into(),
                hlc: "h".into(),
                device: "d".into(),
                body: serde_json::json!({"type": "x"}),
            },
        };
        let v = serde_json::to_value(&e).unwrap();
        assert_eq!(v["seq"], 7);
        assert_eq!(v["id"], "e1");
        let back: SeqEvent = serde_json::from_value(v).unwrap();
        assert_eq!(back, e);
    }

    #[test]
    fn book_ids() {
        assert!(valid_book_id("hillside-cellars"));
        assert!(valid_book_id("w_2026"));
        assert!(!valid_book_id(""));
        assert!(!valid_book_id("Upper"));
        assert!(!valid_book_id("../etc"));
        assert!(!valid_book_id(&"a".repeat(65)));
    }
}
