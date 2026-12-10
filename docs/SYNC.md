# Self-hosted sync

Gallonbook works offline on one device. To share one book between the office computer and a tablet in the
cellar (or between partners), run `gallonbook-sync` somewhere both can reach.

## How it works

- Every change is an immutable **event** with a unique id and a hybrid-logical-clock stamp.
- A device **pushes** the events it created and **pulls** the events it has not seen, using the server's
  sequence number as a cursor. Pushes are idempotent, so retries are safe.
- After pulling, the device replays the whole log into its ledger. Because each cellar entry records explicit
  volumes, lots and tax classes, every device computes the same postings and the same report.
- Vessels, blocks and winery details are last-writer-wins by clock stamp.
- If two people log conflicting work offline (both empty the same tank), both entries are kept and the tank
  shows a negative or mixed balance on the cellar screen until someone gauges it or voids an entry. Nothing is
  silently discarded.

The app syncs at start-up, every five minutes while it is open, and when you tap the sync status.

## Run the server with Docker Compose and Caddy

```yaml
# compose.yaml
services:
  gallonbook-sync:
    image: ghcr.io/lobojoel2003/gallonbook-sync:latest
    restart: unless-stopped
    volumes:
      - gallonbook-sync:/data
  caddy:
    image: caddy:2
    restart: unless-stopped
    ports: ["80:80", "443:443"]
    volumes:
      - ./Caddyfile:/etc/caddy/Caddyfile:ro
      - caddy-data:/data
volumes:
  gallonbook-sync:
  caddy-data:
```

```text
# Caddyfile
sync.example.org {
  reverse_proxy gallonbook-sync:8787
}
```

```bash
docker compose up -d
docker compose exec gallonbook-sync gallonbook-sync token create --book my-winery --label "office desktop"
docker compose exec gallonbook-sync gallonbook-sync token create --book my-winery --label "cellar tablet"
```

Each command prints a token once; only its SHA-256 is stored. Give each device its own token so you can revoke
one (`gallonbook-sync token revoke <id>`) without touching the others.

## Connect devices

In the app: **Setup → Sync**, enter `https://sync.example.org`, the book id (`my-winery`) and the token, then
**Save**. From the command line:

```bash
gallonbook sync --url https://sync.example.org --book-id my-winery --token gbs_...
```

## Back up

The server's state is one SQLite file in the `/data` volume (`gallonbook-sync.db`). Every device also holds the
complete history, and `gallonbook export --out backup.jsonl` writes it as JSON lines that `gallonbook import` can
restore into any book.

## Protocol

| Method | Path | Body / query | Response |
| --- | --- | --- | --- |
| `GET` | `/healthz` | – | `ok` |
| `GET` | `/v1/info` | – | `{name, version, build, protocol}` |
| `POST` | `/v1/books/{book}/events` | `{events: [{id, hlc, device, body}]}`, at most 1,000 | `{accepted, duplicates, head}` |
| `GET` | `/v1/books/{book}/events` | `?after=<seq>&limit=<n ≤ 1000>` | `{events: [{seq, id, hlc, device, body}], head, more}` |

Book routes require `Authorization: Bearer <token>`, and the token must belong to that book (`403` otherwise).
Book ids are lowercase letters, digits, `-` and `_`, at most 64 characters. The wire types are in
[`gallonbook-sync-proto`](../crates/gallonbook-sync-proto/src/lib.rs); `PROTOCOL_VERSION` is bumped on any
incompatible change and clients refuse to sync with a server that speaks a different one.
