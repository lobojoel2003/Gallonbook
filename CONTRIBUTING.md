# Contributing to Gallonbook

Thanks for helping. Gallonbook is used to prepare a federal report, so correctness matters more than features:
every change that touches the ledger or the report needs a test that shows the numbers.

## Ways to help

- **Report a wrong number.** If a line of the report is wrong for your situation, open an issue with the
  entries involved (`gallonbook export` produces a complete JSON-lines history; remove anything private) and
  what you expected on which line.
- **Check the form mapping** in [docs/FORM-5120-17.md](docs/FORM-5120-17.md) against the revision you file.
- **Improve the cellar workflow**: entry forms, tablet ergonomics, accessibility.
- **Translations, docs and screenshots.**

## Development setup

You need Rust 1.94+ (`rustup` recommended), Node.js 22 and, on Linux, the Tauri system libraries:

```bash
sudo apt install libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf libxdo-dev
```

```bash
npm ci
npm run tauri dev                    # desktop app with hot reload
```

Or work in a browser against the HTTP server:

```bash
cargo run -p gallonbook-cli -- --book dev.gallonbook demo
cargo run -p gallonbook-cli -- --book dev.gallonbook serve   # API on :7878
npm run dev                                                   # UI on :1420, proxies /api
```

## Before you open a pull request

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm run check && npm test
cargo build -p gallonbook-cli && npm run build && npm run e2e
```

CI runs all of these on Linux, plus desktop builds on macOS and Windows.

## Where things live

| Path | What |
| --- | --- |
| `crates/gallonbook-core/src/ledger.rs` | Entry → postings. Every new entry type needs a balance test here. |
| `crates/gallonbook-core/src/form.rs` | The Form 5120.17 line layout (data only). |
| `crates/gallonbook-core/src/report.rs` | Report computation, checks, drill-down, filing. |
| `crates/gallonbook-core/src/cellar.rs` | Validating user intents into explicit entries. |
| `crates/gallonbook-core/src/api.rs` | The JSON API every front end uses. |
| `crates/gallonbook-core/src/demo.rs` | The demo winery, also the main integration fixture. |
| `src/` | Svelte 5 UI (runes). `src/lib/api.ts` picks Tauri IPC or HTTP. |
| `e2e/` | Playwright tests. |

## Guidelines

- **Entries must stay explicit.** Postings are computed from an entry alone, never from current state, so
  every device replays the same events into the same ledger. Put lookups in `cellar.rs`, not `ledger.rs`.
- **Never change the meaning of an existing event.** Books and sync servers store events forever. Add new
  fields with serde defaults, or new variants.
- **Gallons are integers** (thousandths). Convert at the edges.
- Keep the UI usable with wet hands: 48 px targets, no hover-only actions, clear numbers.
- Write commit messages in the imperative ("Add bottle count entry"), with a body explaining why when it isn't
  obvious.

## Releases

Maintainers cut releases as described in [RELEASING.md](RELEASING.md).

## License

By contributing, you agree that your contributions are licensed under the GNU GPL v3 or later, or, for
`crates/gallonbook-sync-server`, the GNU AGPL v3 or later.
