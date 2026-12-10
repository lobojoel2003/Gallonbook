//! SQLite storage. The `events` table is the source of truth; every other
//! table is a projection that can be rebuilt by replaying events in clock
//! order. Local writes are applied incrementally, synced events trigger a
//! rebuild.

use crate::class::TaxClass;
use crate::error::{Error, Result};
use crate::hlc::HlcClock;
use crate::ledger::{self, Account, Flow, Posting};
use crate::lineage::{self, LotEffect, LotInput, LotSource};
use crate::model::*;
use crate::units::Gallons;
use chrono::NaiveDate;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const SCHEMA_VERSION: i64 = 1;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS events (
    seq        INTEGER PRIMARY KEY AUTOINCREMENT,
    id         TEXT NOT NULL UNIQUE,
    hlc        TEXT NOT NULL,
    device     TEXT NOT NULL,
    type       TEXT NOT NULL,
    body       TEXT NOT NULL,
    origin     TEXT NOT NULL DEFAULT 'local',
    pushed     INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS events_hlc ON events(hlc, id);
CREATE INDEX IF NOT EXISTS events_unpushed ON events(pushed, seq);

CREATE TABLE IF NOT EXISTS winery (
    id   INTEGER PRIMARY KEY CHECK (id = 1),
    body TEXT NOT NULL,
    hlc  TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS vessels (
    id   TEXT PRIMARY KEY,
    code TEXT NOT NULL,
    body TEXT NOT NULL,
    hlc  TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS blocks (
    id   TEXT PRIMARY KEY,
    code TEXT NOT NULL,
    body TEXT NOT NULL,
    hlc  TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS entries (
    id          TEXT PRIMARY KEY,
    date        TEXT NOT NULL,
    kind        TEXT NOT NULL,
    body        TEXT NOT NULL,
    hlc         TEXT NOT NULL,
    voided      INTEGER NOT NULL DEFAULT 0,
    void_reason TEXT NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS entries_date ON entries(date, hlc);
CREATE TABLE IF NOT EXISTS postings (
    id        INTEGER PRIMARY KEY,
    entry_id  TEXT NOT NULL,
    date      TEXT NOT NULL,
    account   TEXT NOT NULL,
    vessel_id TEXT,
    lot_id    TEXT,
    flow      TEXT,
    label     TEXT,
    class     TEXT NOT NULL,
    milli     INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS postings_entry ON postings(entry_id);
CREATE INDEX IF NOT EXISTS postings_date ON postings(date);
CREATE INDEX IF NOT EXISTS postings_vessel ON postings(vessel_id, lot_id, class, date);
CREATE INDEX IF NOT EXISTS postings_lot ON postings(lot_id);
CREATE TABLE IF NOT EXISTS lots (
    id            TEXT PRIMARY KEY,
    code          TEXT NOT NULL,
    created_entry TEXT NOT NULL,
    created_date  TEXT NOT NULL,
    vintage       INTEGER,
    origin        TEXT NOT NULL,
    bottle_ml     INTEGER,
    bottled       INTEGER NOT NULL DEFAULT 0,
    class         TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS lot_inputs (
    id       INTEGER PRIMARY KEY,
    lot_id   TEXT NOT NULL,
    entry_id TEXT NOT NULL,
    source   TEXT NOT NULL,
    milli    INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS lot_inputs_lot ON lot_inputs(lot_id);
CREATE TABLE IF NOT EXISTS filings (
    period_key TEXT PRIMARY KEY,
    body       TEXT NOT NULL,
    hlc        TEXT NOT NULL
);
"#;

const PROJECTION_TABLES: [&str; 8] = [
    "winery",
    "vessels",
    "blocks",
    "entries",
    "postings",
    "lots",
    "lot_inputs",
    "filings",
];

/// An open Gallonbook book (one winery's records).
pub struct Book {
    pub(crate) conn: Connection,
    pub(crate) clock: HlcClock,
    path: Option<PathBuf>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EntryRow {
    #[serde(flatten)]
    pub entry: Entry,
    pub hlc: String,
    pub voided: bool,
    pub void_reason: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LotRow {
    pub id: Id,
    pub code: String,
    pub created_entry: Id,
    pub created_date: NaiveDate,
    pub vintage: Option<i32>,
    pub origin: String,
    pub bottle_ml: Option<u32>,
    pub bottled: bool,
    pub class: TaxClass,
}

/// A non-zero balance in an inventory account.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Balance {
    pub account: String,
    pub vessel_id: Option<Id>,
    pub lot_id: Id,
    pub class: TaxClass,
    pub gallons: Gallons,
}

/// A flow posting with its entry, for building and explaining the report.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FlowRow {
    pub entry_id: Id,
    pub date: NaiveDate,
    pub flow: Flow,
    pub label: Option<String>,
    pub class: TaxClass,
    pub amount: Gallons,
}

#[derive(Clone, Debug, Default)]
pub struct EntryFilter {
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    pub kind: Option<String>,
    pub vessel_id: Option<Id>,
    pub lot_id: Option<Id>,
    pub include_voided: bool,
    pub limit: Option<usize>,
    pub ids: Option<Vec<Id>>,
}

fn parse_date(s: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map_err(|e| Error::Invalid(format!("bad date {s}: {e}")))
}

fn parse_class(s: &str) -> Result<TaxClass> {
    s.parse::<TaxClass>().map_err(Error::Invalid)
}

impl Book {
    /// Open (or create) a book at `path`.
    pub fn open(path: impl AsRef<Path>) -> Result<Book> {
        let path = path.as_ref();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        Self::init(conn, Some(path.to_path_buf()))
    }

    /// A throwaway book, used by tests and the demo.
    pub fn open_in_memory() -> Result<Book> {
        Self::init(Connection::open_in_memory()?, None)
    }

    fn init(conn: Connection, path: Option<PathBuf>) -> Result<Book> {
        conn.execute_batch(SCHEMA)?;
        let version: Option<String> = conn
            .query_row(
                "SELECT value FROM meta WHERE key='schema_version'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        match version.as_deref().map(str::parse::<i64>) {
            None => {
                conn.execute(
                    "INSERT INTO meta(key, value) VALUES('schema_version', ?1)",
                    params![SCHEMA_VERSION.to_string()],
                )?;
            }
            Some(Ok(v)) if v > SCHEMA_VERSION => {
                return Err(Error::Invalid(format!(
                    "this book was written by a newer Gallonbook (schema {v}); please upgrade"
                )));
            }
            _ => {}
        }
        let device: Option<String> = conn
            .query_row("SELECT value FROM meta WHERE key='device_id'", [], |r| {
                r.get(0)
            })
            .optional()?;
        let device = match device {
            Some(d) => d,
            None => {
                let d = uuid::Uuid::new_v4().simple().to_string()[..12].to_string();
                conn.execute(
                    "INSERT INTO meta(key, value) VALUES('device_id', ?1)",
                    params![d],
                )?;
                d
            }
        };
        let last: Option<String> = conn
            .query_row("SELECT MAX(hlc) FROM events", [], |r| r.get(0))
            .optional()?
            .flatten();
        let clock = HlcClock::new(device, last.as_deref());
        Ok(Book { conn, clock, path })
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn device_id(&self) -> &str {
        self.clock.device()
    }

    pub fn meta(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM meta WHERE key=?1", params![key], |r| {
                r.get(0)
            })
            .optional()?)
    }

    pub fn set_meta(&self, key: &str, value: Option<&str>) -> Result<()> {
        match value {
            Some(v) => self.conn.execute(
                "INSERT INTO meta(key, value) VALUES(?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                params![key, v],
            )?,
            None => self
                .conn
                .execute("DELETE FROM meta WHERE key=?1", params![key])?,
        };
        Ok(())
    }

    /// Record a new local event and apply it.
    pub fn append(&mut self, body: EventBody) -> Result<Event> {
        let event = Event {
            id: new_id(),
            hlc: self.clock.tick(),
            device: self.clock.device().to_string(),
            body,
        };
        let tx = self.conn.transaction()?;
        insert_event(&tx, &event, "local", false)?;
        apply(&tx, &event)?;
        tx.commit()?;
        Ok(event)
    }

    /// Store events received from elsewhere (sync or import). Returns how
    /// many were new. Rebuilds the projection when anything was added.
    pub fn ingest(&mut self, events: &[Event]) -> Result<usize> {
        let tx = self.conn.transaction()?;
        let mut added = 0;
        for e in events {
            if insert_event(&tx, e, "remote", true)? {
                added += 1;
            }
            self.clock.observe(&e.hlc);
        }
        if added > 0 {
            rebuild_in(&tx)?;
        }
        tx.commit()?;
        Ok(added)
    }

    /// Replay every event into fresh projection tables.
    pub fn rebuild(&mut self) -> Result<()> {
        let tx = self.conn.transaction()?;
        rebuild_in(&tx)?;
        tx.commit()?;
        Ok(())
    }

    pub fn events_after(&self, seq: i64, limit: usize) -> Result<Vec<(i64, Event)>> {
        let mut stmt = self.conn.prepare(
            "SELECT seq, id, hlc, device, body FROM events WHERE seq > ?1 ORDER BY seq LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![seq, limit as i64], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (seq, id, hlc, device, body) = row?;
            out.push((
                seq,
                Event {
                    id,
                    hlc,
                    device,
                    body: serde_json::from_str(&body)?,
                },
            ));
        }
        Ok(out)
    }

    pub fn unpushed_events(&self, limit: usize) -> Result<Vec<(i64, Event)>> {
        let mut stmt = self.conn.prepare(
            "SELECT seq, id, hlc, device, body FROM events WHERE pushed = 0 ORDER BY seq LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (seq, id, hlc, device, body) = row?;
            out.push((
                seq,
                Event {
                    id,
                    hlc,
                    device,
                    body: serde_json::from_str(&body)?,
                },
            ));
        }
        Ok(out)
    }

    pub fn mark_pushed(&self, up_to_seq: i64, ids: &[String]) -> Result<()> {
        let mut stmt = self
            .conn
            .prepare("UPDATE events SET pushed = 1 WHERE id = ?1 AND seq <= ?2")?;
        for id in ids {
            stmt.execute(params![id, up_to_seq])?;
        }
        Ok(())
    }

    pub fn event_count(&self) -> Result<(i64, i64)> {
        Ok(self.conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(pushed = 0), 0) FROM events",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?)
    }

    // ---------------------------------------------------------------- reads

    pub fn winery(&self) -> Result<Winery> {
        let body: Option<String> = self
            .conn
            .query_row("SELECT body FROM winery WHERE id = 1", [], |r| r.get(0))
            .optional()?;
        Ok(match body {
            Some(b) => serde_json::from_str(&b)?,
            None => Winery::default(),
        })
    }

    pub fn is_initialized(&self) -> Result<bool> {
        Ok(self
            .conn
            .query_row("SELECT COUNT(*) FROM winery", [], |r| r.get::<_, i64>(0))?
            > 0)
    }

    pub fn vessels(&self) -> Result<Vec<Vessel>> {
        let mut stmt = self.conn.prepare("SELECT body FROM vessels")?;
        let mut out: Vec<Vessel> = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .map(|b| Ok(serde_json::from_str::<Vessel>(&b?)?))
            .collect::<Result<_>>()?;
        out.sort_by(|a, b| natural_cmp(&a.code, &b.code));
        Ok(out)
    }

    pub fn vessel(&self, id: &str) -> Result<Vessel> {
        let body: Option<String> = self
            .conn
            .query_row("SELECT body FROM vessels WHERE id = ?1", params![id], |r| {
                r.get(0)
            })
            .optional()?;
        match body {
            Some(b) => Ok(serde_json::from_str(&b)?),
            None => Err(Error::NotFound(format!("vessel {id}"))),
        }
    }

    pub fn blocks(&self) -> Result<Vec<Block>> {
        let mut stmt = self.conn.prepare("SELECT body FROM blocks")?;
        let mut out: Vec<Block> = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .map(|b| Ok(serde_json::from_str::<Block>(&b?)?))
            .collect::<Result<_>>()?;
        out.sort_by(|a, b| natural_cmp(&a.code, &b.code));
        Ok(out)
    }

    pub fn block_map(&self) -> Result<HashMap<Id, Block>> {
        Ok(self
            .blocks()?
            .into_iter()
            .map(|b| (b.id.clone(), b))
            .collect())
    }

    pub fn entries(&self, f: &EntryFilter) -> Result<Vec<EntryRow>> {
        let mut sql =
            String::from("SELECT body, hlc, voided, void_reason FROM entries e WHERE 1=1");
        let mut args: Vec<rusqlite::types::Value> = Vec::new();
        if !f.include_voided {
            sql.push_str(" AND voided = 0");
        }
        if let Some(d) = f.from {
            sql.push_str(" AND date >= ?");
            args.push(d.to_string().into());
        }
        if let Some(d) = f.to {
            sql.push_str(" AND date <= ?");
            args.push(d.to_string().into());
        }
        if let Some(k) = &f.kind {
            sql.push_str(" AND kind = ?");
            args.push(k.clone().into());
        }
        if let Some(v) = &f.vessel_id {
            sql.push_str(" AND (EXISTS (SELECT 1 FROM postings p WHERE p.entry_id = e.id AND p.vessel_id = ?) OR body LIKE ?)");
            args.push(v.clone().into());
            args.push(format!("%\"{v}\"%").into());
        }
        if let Some(l) = &f.lot_id {
            sql.push_str(" AND (EXISTS (SELECT 1 FROM postings p WHERE p.entry_id = e.id AND p.lot_id = ?) OR EXISTS (SELECT 1 FROM lot_inputs i WHERE i.entry_id = e.id AND i.lot_id = ?))");
            args.push(l.clone().into());
            args.push(l.clone().into());
        }
        if let Some(ids) = &f.ids {
            if ids.is_empty() {
                return Ok(vec![]);
            }
            sql.push_str(" AND id IN (");
            for (i, id) in ids.iter().enumerate() {
                if i > 0 {
                    sql.push(',');
                }
                sql.push('?');
                args.push(id.clone().into());
            }
            sql.push(')');
        }
        sql.push_str(" ORDER BY date DESC, hlc DESC");
        if let Some(n) = f.limit {
            sql.push_str(&format!(" LIMIT {n}"));
        }
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(args), |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (body, hlc, voided, void_reason) = row?;
            out.push(EntryRow {
                entry: serde_json::from_str(&body)?,
                hlc,
                voided: voided != 0,
                void_reason,
            });
        }
        Ok(out)
    }

    pub fn entry(&self, id: &str) -> Result<EntryRow> {
        let row = self
            .conn
            .query_row(
                "SELECT body, hlc, voided, void_reason FROM entries WHERE id = ?1",
                params![id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, String>(3)?,
                    ))
                },
            )
            .optional()?;
        match row {
            Some((body, hlc, voided, void_reason)) => Ok(EntryRow {
                entry: serde_json::from_str(&body)?,
                hlc,
                voided: voided != 0,
                void_reason,
            }),
            None => Err(Error::NotFound(format!("entry {id}"))),
        }
    }

    pub fn entry_postings(&self, entry_id: &str) -> Result<Vec<Posting>> {
        let mut stmt = self.conn.prepare(
            "SELECT account, vessel_id, lot_id, flow, label, class, milli
             FROM postings WHERE entry_id = ?1 ORDER BY id",
        )?;
        let rows = stmt.query_map(params![entry_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, i64>(6)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (account, vessel, lot, flow, label, class, milli) = row?;
            let account = match account.as_str() {
                "bulk" => Account::Bulk {
                    vessel_id: vessel.unwrap_or_default(),
                    lot_id: lot.unwrap_or_default(),
                },
                "bottled" => Account::Bottled {
                    lot_id: lot.unwrap_or_default(),
                },
                _ => Account::Flow {
                    flow: flow
                        .as_deref()
                        .and_then(Flow::from_key)
                        .ok_or_else(|| Error::Invalid("unknown flow".into()))?,
                    label,
                },
            };
            out.push(Posting {
                account,
                class: parse_class(&class)?,
                amount: Gallons(milli),
            });
        }
        Ok(out)
    }

    pub fn lots(&self) -> Result<Vec<LotRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, code, created_entry, created_date, vintage, origin, bottle_ml, bottled, class
             FROM lots ORDER BY created_date DESC, code",
        )?;
        let rows = stmt.query_map([], lot_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r??);
        }
        Ok(out)
    }

    pub fn lot(&self, id: &str) -> Result<LotRow> {
        let row = self
            .conn
            .query_row(
                "SELECT id, code, created_entry, created_date, vintage, origin, bottle_ml, bottled, class
                 FROM lots WHERE id = ?1",
                params![id],
                lot_row,
            )
            .optional()?;
        match row {
            Some(r) => r,
            None => Err(Error::NotFound(format!("lot {id}"))),
        }
    }

    pub fn lot_by_code(&self, code: &str) -> Result<Option<LotRow>> {
        let row = self
            .conn
            .query_row(
                "SELECT id, code, created_entry, created_date, vintage, origin, bottle_ml, bottled, class
                 FROM lots WHERE code = ?1 COLLATE NOCASE",
                params![code],
                lot_row,
            )
            .optional()?;
        row.transpose()
    }

    pub fn lot_inputs(&self) -> Result<HashMap<Id, Vec<LotInput>>> {
        let mut stmt = self
            .conn
            .prepare("SELECT lot_id, source, milli FROM lot_inputs ORDER BY id")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?;
        let mut out: HashMap<Id, Vec<LotInput>> = HashMap::new();
        for row in rows {
            let (lot, source, milli) = row?;
            let source: LotSource = serde_json::from_str(&source)?;
            out.entry(lot).or_default().push(LotInput {
                source,
                gallons: Gallons(milli),
            });
        }
        Ok(out)
    }

    /// Non-zero inventory balances, optionally as of the end of `as_of`.
    pub fn balances(&self, as_of: Option<NaiveDate>) -> Result<Vec<Balance>> {
        self.balances_where(as_of, false)
    }

    /// Balances strictly before `date` (opening balances of a period).
    pub fn balances_before(&self, date: NaiveDate) -> Result<Vec<Balance>> {
        self.balances_where(Some(date), true)
    }

    fn balances_where(&self, date: Option<NaiveDate>, strict: bool) -> Result<Vec<Balance>> {
        let cond = match (date, strict) {
            (None, _) => "",
            (Some(_), false) => "AND date <= ?1",
            (Some(_), true) => "AND date < ?1",
        };
        let sql = format!(
            "SELECT account, vessel_id, lot_id, class, SUM(milli) FROM postings
             WHERE account IN ('bulk', 'bottled') {cond}
             GROUP BY account, vessel_id, lot_id, class
             HAVING SUM(milli) != 0"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let map = |r: &rusqlite::Row<'_>| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
            ))
        };
        let rows: Vec<_> = match date {
            Some(d) => stmt
                .query_map(params![d.to_string()], map)?
                .collect::<rusqlite::Result<_>>()?,
            None => stmt.query_map([], map)?.collect::<rusqlite::Result<_>>()?,
        };
        rows.into_iter()
            .map(|(account, vessel_id, lot_id, class, milli)| {
                Ok(Balance {
                    account,
                    vessel_id,
                    lot_id: lot_id.unwrap_or_default(),
                    class: parse_class(&class)?,
                    gallons: Gallons(milli),
                })
            })
            .collect()
    }

    /// The smallest balance a holding reaches on or after `date`. A new
    /// withdrawal dated `date` must not exceed this, or the account would go
    /// negative later on.
    pub fn available(
        &self,
        account: &str,
        vessel_id: Option<&str>,
        lot_id: &str,
        class: TaxClass,
        date: NaiveDate,
    ) -> Result<Gallons> {
        let mut stmt = self.conn.prepare(
            "SELECT date, SUM(milli) FROM postings
             WHERE account = ?1 AND COALESCE(vessel_id, '') = ?2 AND lot_id = ?3 AND class = ?4
             GROUP BY date ORDER BY date",
        )?;
        let rows = stmt.query_map(
            params![account, vessel_id.unwrap_or(""), lot_id, class.key()],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
        )?;
        let mut running = 0i64;
        let mut min_after: Option<i64> = None;
        let key = date.to_string();
        for row in rows {
            let (d, sum) = row?;
            running += sum;
            if d >= key {
                min_after = Some(min_after.map_or(running, |m| m.min(running)));
            }
        }
        // No postings on/after the date: the balance as of the date is the
        // running total.
        Ok(Gallons(min_after.unwrap_or(running)))
    }

    pub fn flows_between(&self, start: NaiveDate, end: NaiveDate) -> Result<Vec<FlowRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT entry_id, date, flow, label, class, milli FROM postings
             WHERE account = 'flow' AND date >= ?1 AND date <= ?2 ORDER BY date, id",
        )?;
        let rows = stmt.query_map(params![start.to_string(), end.to_string()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, i64>(5)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (entry_id, date, flow, label, class, milli) = row?;
            out.push(FlowRow {
                entry_id,
                date: parse_date(&date)?,
                flow: flow
                    .as_deref()
                    .and_then(Flow::from_key)
                    .ok_or_else(|| Error::Invalid("unknown flow".into()))?,
                label,
                class: parse_class(&class)?,
                amount: Gallons(milli),
            });
        }
        Ok(out)
    }

    /// Daily totals of all inventory accounts by section and class, for the
    /// running ledger chart.
    pub fn daily_inventory_changes(&self) -> Result<Vec<(NaiveDate, String, TaxClass, Gallons)>> {
        let mut stmt = self.conn.prepare(
            "SELECT date, account, class, SUM(milli) FROM postings
             WHERE account IN ('bulk', 'bottled')
             GROUP BY date, account, class ORDER BY date",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (d, a, c, m) = row?;
            out.push((parse_date(&d)?, a, parse_class(&c)?, Gallons(m)));
        }
        Ok(out)
    }

    pub fn filings(&self) -> Result<Vec<Filing>> {
        let mut stmt = self
            .conn
            .prepare("SELECT body FROM filings ORDER BY period_key")?;
        stmt.query_map([], |r| r.get::<_, String>(0))?
            .map(|b| Ok(serde_json::from_str::<Filing>(&b?)?))
            .collect()
    }

    pub fn first_entry_date(&self) -> Result<Option<NaiveDate>> {
        let d: Option<String> = self
            .conn
            .query_row("SELECT MIN(date) FROM entries WHERE voided = 0", [], |r| {
                r.get(0)
            })
            .optional()?
            .flatten();
        d.map(|d| parse_date(&d)).transpose()
    }
}

fn lot_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Result<LotRow>> {
    let created_date: String = r.get(3)?;
    let class: String = r.get(8)?;
    let bottle_ml: Option<i64> = r.get(6)?;
    Ok((|| {
        Ok(LotRow {
            id: r.get(0)?,
            code: r.get(1)?,
            created_entry: r.get(2)?,
            created_date: parse_date(&created_date)?,
            vintage: r.get(4)?,
            origin: r.get(5)?,
            bottle_ml: bottle_ml.map(|v| v as u32),
            bottled: r.get::<_, i64>(7)? != 0,
            class: parse_class(&class)?,
        })
    })())
}

/// Compare vessel codes so `T2` sorts before `T10`.
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    fn chunks(s: &str) -> Vec<(bool, String)> {
        let mut out: Vec<(bool, String)> = Vec::new();
        for ch in s.chars() {
            let digit = ch.is_ascii_digit();
            match out.last_mut() {
                Some((d, buf)) if *d == digit => buf.push(ch),
                _ => out.push((digit, ch.to_string())),
            }
        }
        out
    }
    let (ca, cb) = (chunks(a), chunks(b));
    for (x, y) in ca.iter().zip(cb.iter()) {
        let ord = match (x.0, y.0) {
            (true, true) => {
                let nx = x.1.trim_start_matches('0');
                let ny = y.1.trim_start_matches('0');
                nx.len().cmp(&ny.len()).then_with(|| nx.cmp(ny))
            }
            _ => x.1.to_lowercase().cmp(&y.1.to_lowercase()),
        };
        if ord != std::cmp::Ordering::Equal {
            return ord;
        }
    }
    ca.len().cmp(&cb.len())
}

fn insert_event(tx: &Transaction<'_>, e: &Event, origin: &str, pushed: bool) -> Result<bool> {
    let n = tx.execute(
        "INSERT OR IGNORE INTO events(id, hlc, device, type, body, origin, pushed)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            e.id,
            e.hlc,
            e.device,
            e.body.type_name(),
            serde_json::to_string(&e.body)?,
            origin,
            pushed as i64
        ],
    )?;
    Ok(n > 0)
}

fn rebuild_in(tx: &Transaction<'_>) -> Result<()> {
    for t in PROJECTION_TABLES {
        tx.execute(&format!("DELETE FROM {t}"), [])?;
    }
    let events: Vec<Event> = {
        let mut stmt = tx.prepare("SELECT id, hlc, device, body FROM events ORDER BY hlc, id")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?;
        let mut v = Vec::new();
        for row in rows {
            let (id, hlc, device, body) = row?;
            v.push(Event {
                id,
                hlc,
                device,
                body: serde_json::from_str(&body)?,
            });
        }
        v
    };
    for e in &events {
        apply(tx, e)?;
    }
    Ok(())
}

/// Last-writer-wins upsert keyed by id.
fn upsert_lww(
    tx: &Transaction<'_>,
    table: &str,
    id: &str,
    code: &str,
    body: &str,
    hlc: &str,
) -> Result<()> {
    tx.execute(
        &format!(
            "INSERT INTO {table}(id, code, body, hlc) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET code=excluded.code, body=excluded.body, hlc=excluded.hlc
             WHERE excluded.hlc > {table}.hlc"
        ),
        params![id, code, body, hlc],
    )?;
    Ok(())
}

pub(crate) fn apply(tx: &Transaction<'_>, e: &Event) -> Result<()> {
    match &e.body {
        EventBody::WineryUpdated(w) => {
            tx.execute(
                "INSERT INTO winery(id, body, hlc) VALUES (1, ?1, ?2)
                 ON CONFLICT(id) DO UPDATE SET body=excluded.body, hlc=excluded.hlc
                 WHERE excluded.hlc > winery.hlc",
                params![serde_json::to_string(w)?, e.hlc],
            )?;
        }
        EventBody::VesselUpserted(v) => {
            upsert_lww(
                tx,
                "vessels",
                &v.id,
                &v.code,
                &serde_json::to_string(v)?,
                &e.hlc,
            )?;
        }
        EventBody::BlockUpserted(b) => {
            upsert_lww(
                tx,
                "blocks",
                &b.id,
                &b.code,
                &serde_json::to_string(b)?,
                &e.hlc,
            )?;
        }
        EventBody::EntryRecorded(entry) => {
            let n = tx.execute(
                "INSERT OR IGNORE INTO entries(id, date, kind, body, hlc) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    entry.id,
                    entry.date.to_string(),
                    entry.op.kind(),
                    serde_json::to_string(entry)?,
                    e.hlc
                ],
            )?;
            if n == 0 {
                return Ok(());
            }
            let date = entry.date.to_string();
            {
                let mut stmt = tx.prepare(
                    "INSERT INTO postings(entry_id, date, account, vessel_id, lot_id, flow, label, class, milli)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                )?;
                for p in ledger::postings(entry) {
                    let (vessel, lot, flow, label) = match &p.account {
                        Account::Bulk { vessel_id, lot_id } => {
                            (Some(vessel_id.clone()), Some(lot_id.clone()), None, None)
                        }
                        Account::Bottled { lot_id } => (None, Some(lot_id.clone()), None, None),
                        Account::Flow { flow, label } => {
                            (None, None, Some(flow.key()), label.clone())
                        }
                    };
                    stmt.execute(params![
                        entry.id,
                        date,
                        p.account.kind(),
                        vessel,
                        lot,
                        flow,
                        label,
                        p.class.key(),
                        p.amount.milli()
                    ])?;
                }
            }
            for effect in lineage::lot_effects(entry) {
                match effect {
                    LotEffect::Create {
                        lot_id,
                        code,
                        vintage,
                        bottled,
                        bottle_ml,
                        origin,
                        class,
                        inputs,
                    } => {
                        let n = tx.execute(
                            "INSERT OR IGNORE INTO lots(id, code, created_entry, created_date, vintage, origin, bottle_ml, bottled, class)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                            params![
                                lot_id,
                                code,
                                entry.id,
                                date,
                                vintage,
                                origin,
                                bottle_ml.map(|v| v as i64),
                                bottled as i64,
                                class.key()
                            ],
                        )?;
                        if n > 0 {
                            insert_inputs(tx, &lot_id, &entry.id, &inputs)?;
                        }
                    }
                    LotEffect::AddInputs { lot_id, inputs } => {
                        insert_inputs(tx, &lot_id, &entry.id, &inputs)?;
                    }
                }
            }
        }
        EventBody::EntryVoided { entry_id, reason } => {
            let n = tx.execute(
                "UPDATE entries SET voided = 1, void_reason = ?2 WHERE id = ?1 AND voided = 0",
                params![entry_id, reason],
            )?;
            if n > 0 {
                tx.execute(
                    "DELETE FROM postings WHERE entry_id = ?1",
                    params![entry_id],
                )?;
                tx.execute(
                    "DELETE FROM lot_inputs WHERE entry_id = ?1",
                    params![entry_id],
                )?;
                tx.execute(
                    "DELETE FROM lots WHERE created_entry = ?1",
                    params![entry_id],
                )?;
            }
        }
        EventBody::ReportFiled(f) => {
            tx.execute(
                "INSERT INTO filings(period_key, body, hlc) VALUES (?1, ?2, ?3)
                 ON CONFLICT(period_key) DO UPDATE SET body=excluded.body, hlc=excluded.hlc
                 WHERE excluded.hlc > filings.hlc",
                params![f.period_key, serde_json::to_string(f)?, e.hlc],
            )?;
        }
    }
    Ok(())
}

fn insert_inputs(
    tx: &Transaction<'_>,
    lot_id: &str,
    entry_id: &str,
    inputs: &[LotInput],
) -> Result<()> {
    let mut stmt = tx.prepare(
        "INSERT INTO lot_inputs(lot_id, entry_id, source, milli) VALUES (?1, ?2, ?3, ?4)",
    )?;
    for i in inputs {
        stmt.execute(params![
            lot_id,
            entry_id,
            serde_json::to_string(&i.source)?,
            i.gallons.milli()
        ])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_sort() {
        let mut v = vec!["T10", "T2", "B-100", "B-20", "t1"];
        v.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(v, vec!["B-20", "B-100", "t1", "T2", "T10"]);
    }

    #[test]
    fn vessel_upserts_are_last_writer_wins() {
        let mut book = Book::open_in_memory().unwrap();
        let mut v = Vessel {
            id: "v1".into(),
            code: "T1".into(),
            name: String::new(),
            kind: VesselKind::Tank,
            capacity: Gallons::whole(1000),
            location: String::new(),
            active: true,
        };
        book.append(EventBody::VesselUpserted(v.clone())).unwrap();
        v.capacity = Gallons::whole(1200);
        book.append(EventBody::VesselUpserted(v.clone())).unwrap();
        assert_eq!(book.vessel("v1").unwrap().capacity, Gallons::whole(1200));
        book.rebuild().unwrap();
        assert_eq!(book.vessel("v1").unwrap().capacity, Gallons::whole(1200));
    }

    #[test]
    fn reopen_keeps_device_and_clock() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("book.gallonbook");
        let (device, hlc) = {
            let mut b = Book::open(&path).unwrap();
            let e = b
                .append(EventBody::WineryUpdated(Winery::default()))
                .unwrap();
            (b.device_id().to_string(), e.hlc)
        };
        let mut b = Book::open(&path).unwrap();
        assert_eq!(b.device_id(), device);
        let e2 = b
            .append(EventBody::WineryUpdated(Winery::default()))
            .unwrap();
        assert!(e2.hlc > hlc);
    }
}
