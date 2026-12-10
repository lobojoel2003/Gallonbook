# gallonbook-sync

Self-hosted sync server for [Gallonbook](../../README.md). Run it on a small
box in the winery office (or any VPS) and every Gallonbook device that shares
a **book id** and **token** keeps the same cellar log: the office desktop, a
tablet by the tanks, the winemaker's laptop.

The server is deliberately simple. Every change in Gallonbook is an immutable
event with a unique id and a hybrid-logical-clock timestamp, so the server only
stores events per book in arrival order and hands them back. It never reads
event bodies, never merges anything and never computes the report; every
device replays the same events into the same ledger.

Licensed under the **GNU AGPL v3 or later** (see [LICENSE](LICENSE)). If you
offer a modified version to others over a network, you must offer them its
source.

## Run with Docker

```bash
docker run -d --name gallonbook-sync \
  -p 8787:8787 -v gallonbook-sync:/data \
  ghcr.io/lobojoel2003/gallonbook-sync:latest
```

Create a token for your book (the token is printed once; only its SHA-256 is
stored):

```bash
docker exec gallonbook-sync gallonbook-sync token create --book juniper-ridge --label "cellar tablet"
```

Put TLS in front of it (Caddy, nginx, Traefik) before exposing it beyond your
network. A Compose example is in [`docs/SYNC.md`](../../docs/SYNC.md).

## Run the binary

```bash
gallonbook-sync --db /var/lib/gallonbook/sync.db serve --listen 0.0.0.0:8787
gallonbook-sync --db /var/lib/gallonbook/sync.db token create --book juniper-ridge
gallonbook-sync --db /var/lib/gallonbook/sync.db token list
gallonbook-sync --db /var/lib/gallonbook/sync.db token revoke <id>
gallonbook-sync --db /var/lib/gallonbook/sync.db stats
```

| Variable | Default | Meaning |
| --- | --- | --- |
| `GALLONBOOK_SYNC_DB` | `gallonbook-sync.db` | SQLite file |
| `GALLONBOOK_SYNC_LISTEN` | `127.0.0.1:8787` (`0.0.0.0:8787` in the image) | Listen address |
| `GALLONBOOK_SYNC_BOOTSTRAP` | – | `book:token[,book:token]` tokens to ensure at start-up |
| `RUST_LOG` | `info` | Log filter |

## Protocol

| Method | Path | Body | Response |
| --- | --- | --- | --- |
| `GET` | `/healthz` | – | `ok` |
| `GET` | `/v1/info` | – | `{name, version, build, protocol}` |
| `POST` | `/v1/books/{book}/events` | `{events: [{id, hlc, device, body}]}` | `{accepted, duplicates, head}` |
| `GET` | `/v1/books/{book}/events?after=N&limit=M` | – | `{events: [{seq, id, hlc, device, body}], head, more}` |

Book routes need `Authorization: Bearer <token>` and the token must belong to
that book. Pushes are idempotent (same event id is stored once), at most 1,000
events per request. Wire types live in
[`gallonbook-sync-proto`](../gallonbook-sync-proto/src/lib.rs).
