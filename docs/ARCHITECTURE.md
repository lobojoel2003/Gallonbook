# Architecture

Gallonbook is a Rust core with three front ends: a Tauri desktop app, a command-line tool and a small HTTP
server that serves the same UI to browsers. An optional sync server lets several devices share one book.

```mermaid
flowchart TB
  subgraph Front ends
    D["Desktop app<br/>(Tauri 2 + Svelte UI)"]
    W["Browser / tablet<br/>(same Svelte UI)"]
    C["gallonbook CLI"]
  end
  D -- "IPC: api_call(method, params)" --> API
  W -- "HTTP: POST /api/call/{method}" --> S["gallonbook serve"] --> API
  C --> API
  subgraph Core ["gallonbook-core"]
    API["JSON API (api.rs)"] --> CMD["Cellar commands (cellar.rs)<br/>validate intents → explicit entries"]
    CMD --> EV[("Event log<br/>SQLite: events")]
    EV --> PROJ["Projection<br/>vessels · blocks · entries · postings · lots · filings"]
    PROJ --> REP["Form 5120.17 (report.rs, form.rs)"]
    PROJ --> LIN["Lot lineage + label checks (lineage.rs)"]
    REP --> PDF["PDF worksheet (pdf.rs)"]
  end
  EV <-- "push / pull events" --> SYNC["gallonbook-sync<br/>(AGPL relay)"]
```

## The event log

A book is one SQLite file. The `events` table is the only source of truth; every other table is a projection
that can be rebuilt by replaying events in order.

| Event | Meaning |
| --- | --- |
| `winery_updated` | Report header and preferences (last writer wins) |
| `vessel_upserted`, `block_upserted` | Reference data (last writer wins per id) |
| `entry_recorded` | One cellar entry |
| `entry_voided` | Removes an entry's postings and lot effects; the entry stays in the log |
| `report_filed` | Snapshot of a report's values as filed |

Each event has a UUID v7 id and a **hybrid logical clock** stamp (`{ms}-{counter}-{device}`) that sorts the same
way on every device and always moves forward, even if a wall clock is wrong. Local writes are applied to the
projection incrementally; events pulled from sync trigger a full rebuild, which takes milliseconds for a small
winery's history.

## Entries are explicit

The UI sends short *intents* ("rack 480 gallons from T4 into T6"). The command layer checks them against the
book as of the entry's date, including every later entry, so a back-dated withdrawal can never drive a tank
negative afterwards. It then records a fully explicit entry: lot ids, tax classes, book volumes and every gallon
figure. Turning an entry into postings is therefore a pure function of the entry alone, which is what lets two
devices replay the same events into the same ledger without merge logic.

## The double-entry gallon ledger

`ledger::postings(entry)` returns postings in thousandths of a gallon. Accounts are:

- `bulk(vessel, lot)` and `bottled(lot)`: inventory,
- `flow(f)`: a semantic flow such as `a_produced_fermentation`, `a_losses` or `b_removed_taxpaid`, plus juice flows.

Within each tax class, an entry's postings sum to zero (tested for every entry kind). The form template maps flows
to line numbers; on-hand lines are balances of the inventory accounts. Because inventory can only change through
postings with a flow counterpart, Section A and Section B foot by construction, and every number on the report is
the sum of postings with known entry ids, which is how the UI explains any cell.

## Lots and lineage

Crushing creates a lot whose inputs are vineyard blocks (gallons credited pro rata by weight). Blending creates a
lot whose inputs are the source lots, or adds inputs to the destination's lot when topping. Bottling creates a
bottled lot from the bulk lot. `lineage::composition` walks these inputs recursively, weighting by gallons, to
resolve any lot into vineyard blocks and outside sources, guarding against cycles. The label check aggregates that
composition by variety, AVA/county/state and vintage.

## One API, three transports

`api::call(book, method, params) -> JSON` is the whole surface: `dashboard.get`, `vessels.list`,
`entries.record`, `report.get`, `report.cell`, `report.pdf`, `sync.run` and so on (see `api::METHODS`). The desktop
shell registers a single Tauri command that forwards to it; `gallonbook serve` exposes it at
`POST /api/call/{method}`; the CLI's `call` subcommand runs it directly. The Svelte UI picks IPC or HTTP at runtime.

## Sync

See [SYNC.md](SYNC.md). The server stores events per book and hands out a sequence number as a cursor. Clients push
unpushed events (idempotent by id), pull everything after their cursor, ingest new events and rebuild.

## Versions and build metadata

`crates/gallonbook-core/build.rs` (and the server's) stamps the git commit, CI run number, channel and build date into
the binaries from `GALLONBOOK_GIT_SHA`, `GALLONBOOK_BUILD_NUMBER`, `GALLONBOOK_CHANNEL` and `SOURCE_DATE_EPOCH`, falling
back to `git` and `0` for local builds.
