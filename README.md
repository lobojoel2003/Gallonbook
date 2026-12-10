<p align="center">
  <img src="public/favicon.svg" width="96" height="96" alt="Gallonbook logo: a wine tank with a gauge">
</p>

<h1 align="center">Gallonbook</h1>

<p align="center">
  <strong>The cellar log that writes the federal wine report for small wineries.</strong><br>
  Log crush, press, rack, blend and bottle as they happen. Gallonbook keeps a double-entry gallon ledger by tax class<br>
  and fills every line of TTB Form 5120.17, the Report of Wine Premises Operations.
</p>

<p align="center">
  <a href="https://github.com/lobojoel2003/Gallonbook/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/lobojoel2003/Gallonbook/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/lobojoel2003/Gallonbook/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/lobojoel2003/Gallonbook?display_name=tag&sort=semver"></a>
  <a href="LICENSE"><img alt="License: GPL-3.0-or-later" src="https://img.shields.io/badge/app-GPL--3.0--or--later-6b1c33"></a>
  <a href="crates/gallonbook-sync-server/LICENSE"><img alt="Sync server: AGPL-3.0-or-later" src="https://img.shields.io/badge/sync%20server-AGPL--3.0--or--later-6b1c33"></a>
  <img alt="Platforms" src="https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-5d524c">
</p>

<p align="center">
  <img src="docs/images/cellar.png" alt="Gallonbook cellar view: wine on hand, juice fermenting, losses in the last 14 days, the next report due, and every tank with its lot, tax class and fill level" width="100%">
</p>

## Why Gallonbook

Every bonded winery in the United States files **TTB Form 5120.17**, the Report of Wine Premises
Operations. It accounts for every gallon produced, moved between bulk and bottled, lost, and removed
with tax paid, split by tax class. [TTB requires it](https://www.ttb.gov/regulated-commodities/beverage-alcohol/wine/report-of-wine-premises-operations)
annually for wineries with up to 20,000 gallons on hand, quarterly up to 60,000 gallons, and monthly above that.

The US had 11,450 wineries in 2025, per Wine Business Monthly figures [reported by Vinetur](https://vinetur.com/en/2026031197407/us-winery-count-drops-by-3-in-2025-as-closures-hit-nearly-every-state.html).
Most of them are small. They keep cellar notes on paper or in spreadsheets and rebuild the report at the
deadline, which is slow and error-prone. Commercial winery production platforms produce the report inside
paid subscriptions built for larger cellars; the closest open source projects
([vatroom](https://github.com/craigmaas/vatroom), [broply-compliance-tool](https://github.com/juanjo-io/broply-compliance-tool)
for craft breweries) are unmaintained. Gallonbook is a free, local-first alternative.

## What it does

**Log cellar work as it happens.** On a tablet by the tanks, each operation is a short entry: crush,
press, fermentation done, rack, blend or top, treatment, gauge, bottle, count bottles, dump to bulk,
removals (taxpaid, in bond, tasting, export, testing, breakage) and receipts. Big touch targets, vessel
pickers that show what is in every tank, and a live ledger preview while you type.

<p align="center"><img src="docs/images/entry.png" alt="Rack entry form: T2 selected as the source, 600 gallons out, 588 arrived in T1; the ledger preview shows a 12 gallon loss (2.0 percent) posted to line A29" width="88%"></p>

**Volumes reconcile tank by tank.** Every entry records what left and what arrived, so a racking loss,
a short bottling run or a dip that disagrees with the book shows up **the same day**, not at year end.
Losses above your alert threshold are flagged on the cellar screen.

**A running gallon ledger by tax class.** Each entry becomes balanced postings: gallons leave one
account and land in another, or on a line of the form. The ledger is exact to a thousandth of a gallon
and can be viewed as of any date.

<p align="center"><img src="docs/images/ledger.png" alt="Gallon ledger: step chart of bulk wine, bottled wine and juice on hand over twelve months, with tables by tax class and by vessel" width="88%"></p>

**Every line of Form 5120.17, with the entries behind every number.** Gallonbook fills Part I, Section A
(bulk) and Section B (bottled), in all six tax-class columns, checks that line 12 equals line 32 and line 7
equals line 21, and compares the closing inventory with the tank-by-tank book. Tap any number to see the
cellar entries that produced it.

<p align="center">
  <img src="docs/images/report.png" alt="Report page for calendar year 2026: balanced, with Part I Section A lines 1 to 32 filled in by tax class" width="49%">
  <img src="docs/images/drilldown.png" alt="Tapping line A29 opens a drawer listing every racking, pressing, bottling and gauge entry behind the losses figure" width="49%">
</p>

**A PDF worksheet that mirrors the form line for line,** ready to transcribe onto the official form or
Pay.gov, with supporting schedules for juice in fermenters and fruit crushed. Mark a period as filed and
Gallonbook carries its closing balances into line 1 of the next report and warns if later corrections
change a filed number.

<p align="center"><img src="docs/images/pdf.png" alt="Page 1 of the PDF worksheet: header with registry number, EIN and reporting period, then Section A lines 1 to 32 in six tax-class columns" width="60%"></p>

**Lot history from vineyard block to bottle.** Blends and bottlings are traced back through every input,
weighted by the gallons each contributed, so you can see exactly which vineyard blocks went into each
bottling. The label check applies the federal minimums for varietal (75%), appellation (AVA 85%, county or
state 75%) and vintage (85%, or 95% with an AVA) statements. For a recall, trace a block forward to every lot
and bottling that contains it.

<p align="center"><img src="docs/images/lot.png" alt="Lot 25CAB-B: 68 percent block HR-1, 23 percent HR-2, 9 percent HR-3 Merlot; varietal, appellation and vintage checks pass; family tree back to the crush lots" width="88%"></p>

**Local-first, with optional self-hosted sync.** Your book is a SQLite file on your computer and works
offline. If several devices should share it, run the small AGPL sync server on any box you control.

<p align="center">
  <img src="docs/images/cellar-dark.png" alt="Cellar view in dark mode" width="64%">
  <img src="docs/images/phone.png" alt="Cellar view on a phone, with the navigation at the bottom" width="21%">
</p>

## Install

Download the latest release from the [**Releases page**](https://github.com/lobojoel2003/Gallonbook/releases/latest).

| Platform | Desktop app | Command-line tools |
| --- | --- | --- |
| Windows 10/11 | `Gallonbook_x.y.z_x64-setup.exe` or `.msi` | `gallonbook-x.y.z-x86_64-pc-windows-msvc.zip` |
| macOS 11+ (Apple silicon) | `Gallonbook_x.y.z_aarch64.dmg` | `gallonbook-x.y.z-aarch64-apple-darwin.tar.gz` |
| macOS 11+ (Intel) | `Gallonbook_x.y.z_x64.dmg` | `gallonbook-x.y.z-x86_64-apple-darwin.tar.gz` |
| Linux (x86_64) | `.deb`, `.rpm` or `.AppImage` | `gallonbook-x.y.z-x86_64-unknown-linux-gnu.tar.gz` |
| Linux (ARM64) | – | `gallonbook-x.y.z-aarch64-unknown-linux-gnu.tar.gz` |
| Sync server | – | `docker pull ghcr.io/lobojoel2003/gallonbook-sync:latest` |

Every release includes `SHA256SUMS.txt`. The installers are not code-signed yet: on macOS, right-click the
app and choose **Open** the first time; on Windows, choose **More info → Run anyway** in SmartScreen.

## Quick start

1. Open Gallonbook. Create your winery's book (name, TTB registry number, EIN, filing frequency) or
   **load the demo winery**, a fictional cellar with two vintages of work, to look around first.
2. In **Setup**, add your vessels (tanks, fermenters, barrels) and vineyard blocks.
3. Tap **Log entry** whenever something happens in the cellar.
4. Open **Report** at the end of the period, check it balances, export the PDF worksheet, file, and mark it filed.

### On a tablet by the tanks

The desktop app runs on Windows and Linux tablets directly. For iPads and Android tablets, run the same app in
the browser from any computer on the cellar Wi-Fi:

```bash
gallonbook serve --listen 0.0.0.0:7878 --token "a-long-random-secret"
```

Then open `http://<computer-ip>:7878/#token=a-long-random-secret` once on each tablet. Gallonbook refuses to listen
beyond localhost without a token.

### From the command line

```bash
gallonbook --book demo.gallonbook demo                       # load the fictional demo winery
gallonbook --book demo.gallonbook report 2026                # print Form 5120.17 Part I
gallonbook --book demo.gallonbook report 2026 --pdf 5120.pdf # write the PDF worksheet
gallonbook --book demo.gallonbook export --out backup.jsonl  # complete backup of every event
gallonbook version                                           # version, build number, commit
```

Without `--book`, the CLI opens the same book as the desktop app.

## How the ledger works

Every entry is turned into **postings** that sum to zero within each tax class. Inventory accounts are a
lot in a vessel (bulk) or a bottled lot; the counter-accounts are the lines of the form. Because nothing can
enter or leave a tank without a matching form line, the report balances by construction, and every number on
it is a sum of identifiable postings.

```mermaid
flowchart LR
  E["Cellar entry<br/>Rack T4 → T6<br/>500 out, 490 in"] --> P["Postings (class a)<br/>T4: −500<br/>T6: +490<br/>A29 Losses: +10"]
  P --> L[("Gallon ledger<br/>bulk · bottled · form lines")]
  L --> R["Form 5120.17<br/>Part I, sections A and B"]
  L --> V["Tank balances<br/>and reconciliation"]
  L --> T["Lot history<br/>and label checks"]
```

| Entry | What it posts |
| --- | --- |
| Crush | Juice into a vessel (tracked, but not wine yet) |
| Fermentation done | Juice out, wine in, line A2 *Produced by fermentation* |
| Press / rack | Out of the source, into destinations, the difference to A29 *Losses* |
| Blend | Same-class blends move wine; blends across classes use A20 / A5 |
| Treatment | Sweetening A18/A3, wine spirits A19/A4, amelioration A21/A6, effervescent A22/A2 |
| Bottle | A13 *Bottled* → B2 *Bottled*; the drawn-minus-bottled difference to A29 |
| Gauge | Variance to A9 *Inventory gains*, A29, or A30 *Inventory losses* for a physical inventory |
| Removal / receipt | Taxpaid, in bond, distilling material, vinegar, testing, tasting, export, family use, breakage |
| Dump to bulk | B10 → A8 |
| Write-in | Anything else, on the form's write-in lines |

The full line-by-line mapping, rounding rules and reporting frequencies are in
[docs/FORM-5120-17.md](docs/FORM-5120-17.md).

> [!IMPORTANT]
> Gallonbook's PDF is a worksheet, not an official TTB form. Line numbers follow Part I of TTB F 5120.17 for
> activity on or after January 1, 2018; check them against the form revision you file, and remember that the
> person who signs the report is responsible for it. Parts of the form beyond Part I (distilled spirits and
> materials received and used, for example) are not generated; Gallonbook prints supporting schedules for juice
> in fermenters and fruit crushed. This is not legal or tax advice.

## Self-hosted sync

Every change in a Gallonbook book is an immutable event stamped with a hybrid logical clock. Devices push the
events they created and pull everyone else's, then replay the same log into the same ledger, so sync never
needs merge rules for gallons. The server ([`crates/gallonbook-sync-server`](crates/gallonbook-sync-server))
only stores events per book.

```bash
docker run -d --name gallonbook-sync -p 8787:8787 -v gallonbook-sync:/data ghcr.io/lobojoel2003/gallonbook-sync:latest
docker exec gallonbook-sync gallonbook-sync token create --book my-winery --label "office"
```

Then enter the server URL, book id and token in **Setup → Sync** on each device. See [docs/SYNC.md](docs/SYNC.md)
for TLS, backups and the protocol.

## Architecture

```text
Gallonbook/
├── crates/
│   ├── gallonbook-core/         Ledger, event store (SQLite), cellar commands, Form 5120.17,
│   │                            lot lineage, PDF worksheet, JSON API, sync client   (GPL-3.0-or-later)
│   ├── gallonbook-cli/          `gallonbook`: report, PDF, demo, serve (HTTP + web UI), sync, backup
│   ├── gallonbook-sync-proto/   Wire types shared by clients and the server
│   └── gallonbook-sync-server/  `gallonbook-sync`: self-hosted relay, token auth   (AGPL-3.0-or-later)
├── src-tauri/                   Tauri 2 desktop shell: one IPC command into the core API
├── src/                         Svelte 5 UI, shared by the desktop app and `gallonbook serve`
├── e2e/                         Playwright tests against a real server
└── docs/                        Form mapping, architecture, sync, screenshots
```

The desktop app and `gallonbook serve` run the same UI against the same JSON API (IPC in one, HTTP in the
other). More in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Build from source

You need Rust 1.94 or newer and Node.js 22. On Linux, install the WebKitGTK development packages first
(`sudo apt install libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf`); see the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for macOS and Windows.

```bash
git clone https://github.com/lobojoel2003/Gallonbook.git && cd Gallonbook
npm ci
npm run tauri dev                      # desktop app with hot reload
npm run tauri build                    # installers in target/release/bundle/
cargo build --release -p gallonbook-cli -p gallonbook-sync-server
```

For browser development, run `cargo run -p gallonbook-cli -- --book demo.gallonbook serve` in one terminal and
`npm run dev` in another; Vite proxies `/api` to port 7878.

## Tests

```bash
cargo test --workspace     # ledger invariants, report reconciliation, lineage, sync convergence, HTTP APIs
npm test                   # UI unit tests
npm run check              # Svelte and TypeScript type-check
cargo build -p gallonbook-cli && npm run build && npm run e2e   # Playwright end-to-end tests
```

The core tests include the full demo winery: every entry is checked to post balanced postings, both years'
reports must reconcile, and two books syncing through a real server must produce identical reports.

## Versions, builds and releases

Gallonbook follows [Semantic Versioning](https://semver.org). One version, set in the workspace `Cargo.toml`,
covers the desktop app, CLI, sync server and UI; `node scripts/version.mjs check` enforces it in CI. Every
binary is stamped with its version, CI build number, commit and build date:

```text
$ gallonbook version
gallonbook 0.1.0
build      27
commit     5f3c2a91d04e
date       2026-12-10
channel    release
book       /home/maya/.local/share/io.github.lobojoel2003.gallonbook/book.gallonbook
```

The same details appear in the app under **Setup → About**, on the sync server's `/v1/info`, and in the PDF footer.

| Workflow | Runs on | What it does |
| --- | --- | --- |
| [CI](.github/workflows/ci.yml) | every push to `main` and every pull request | Version check; `rustfmt`, `clippy -D warnings` and tests; minimum Rust version; UI type-check, tests and build; Playwright end-to-end tests; desktop builds on Linux, macOS and Windows; sync server image (pushed as `edge` from `main`) |
| [Release](.github/workflows/release.yml) | tags `v*.*.*` | Installers for every desktop platform, CLI and server archives for five targets, a multi-arch container image, checksums, and a GitHub release with notes from [CHANGELOG.md](CHANGELOG.md) |

To cut a release: `node scripts/version.mjs set X.Y.Z`, add a `## [X.Y.Z]` section to the changelog, commit,
then `git tag vX.Y.Z && git push origin vX.Y.Z`. Details in [RELEASING.md](RELEASING.md).

## Contributing

Bug reports from people who file the 5120.17 are especially welcome: if a line is wrong for your situation,
open an issue with the entries involved. See [CONTRIBUTING.md](CONTRIBUTING.md) for the development setup and
[SECURITY.md](SECURITY.md) for reporting vulnerabilities.

## License

- The desktop app, UI, core library, CLI and protocol crate are licensed under the
  [GNU General Public License v3.0 or later](LICENSE).
- The sync server is licensed under the
  [GNU Affero General Public License v3.0 or later](crates/gallonbook-sync-server/LICENSE).

Gallonbook is not affiliated with or endorsed by the Alcohol and Tobacco Tax and Trade Bureau.
