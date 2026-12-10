//! Gallonbook core: a cellar log for small wineries that keeps a double-entry
//! gallon ledger by tax class and fills TTB Form 5120.17 from it.
//!
//! * [`store::Book`] is an append-only event log in SQLite with a rebuildable
//!   projection (vessels, lots, entries, ledger postings).
//! * [`cellar`] turns short cellar intents into explicit, validated entries.
//! * [`ledger`] maps every entry to balanced postings by tax class.
//! * [`report`] builds Form 5120.17 Part I from the postings, with the entries
//!   behind every number; [`pdf`] renders it.
//! * [`lineage`] traces lots back to vineyard blocks and checks label rules.
//! * [`api`] is the JSON API every front end uses.

pub mod api;
pub mod build_info;
pub mod cellar;
pub mod class;
pub mod demo;
pub mod describe;
pub mod error;
pub mod form;
pub mod hlc;
pub mod ledger;
pub mod lineage;
pub mod model;
pub mod pdf;
pub mod report;
pub mod store;
pub mod sync;
pub mod units;

pub use error::{Error, Result};
pub use store::Book;
