# Changelog

All notable changes to Gallonbook are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). The release workflow publishes the section for
each version as its GitHub release notes.

## [Unreleased]

## [0.1.0] - 2026-12-10

The first release: a complete cellar log that fills Part I of TTB Form 5120.17.

### Added

- **Cellar log** with thirteen entry types: crush, press, fermentation done, rack/transfer (including barrel
  down to many vessels), blend or top, treatment (sweetening, wine spirits, amelioration, made effervescent),
  gauge/dip and physical inventory, bottle, bottle count, dump to bulk, removals (taxpaid, in bond,
  distilling material, vinegar, testing, tasting, export, family use, breakage, casualty) and receipts
  (in bond, taxpaid returns).
- **Double-entry gallon ledger** by tax class, exact to a thousandth of a gallon. Every entry's postings
  balance within each class, and every entry is checked against the book as of its date, including later
  entries, so tanks can never be overdrawn by a back-dated entry.
- **Same-day reconciliation**: transfer, bottling and blending losses post the day they happen, with a
  configurable loss alert; gauges post variances to the right line; stale gauges are flagged.
- **TTB Form 5120.17 Part I**, sections A and B, in all six tax-class columns, with reconciliation checks,
  write-in line assignment, whole-gallon or tenths rounding, filing frequency suggestions and due dates.
- **Drill-down** from any number on the report to the cellar entries or tank balances behind it.
- **PDF worksheet** mirroring the form line for line, with supporting schedules for juice in fermenters and
  fruit crushed.
- **Filed reports**: snapshots carry closing balances into the next report and flag later changes that
  would need an amended report.
- **Lot history** from vineyard block to bottling, weighted by gallons, with varietal, appellation and
  vintage label checks and a forward trace from any block for recalls.
- **Desktop app** for Windows, macOS and Linux (Tauri 2), tablet-first, with light and dark themes.
- **`gallonbook` CLI**: print or export reports, load the demo winery, back up and restore, call the API,
  and `serve` the app to tablets on the cellar network with token protection.
- **Self-hosted sync**: an event log with hybrid logical clocks, and the `gallonbook-sync` relay server
  (AGPL) with per-book tokens, published as a multi-arch container image.
- **Demo winery** with two fictional vintages of cellar work.
- Build metadata (version, CI build number, commit, date) in every binary, the About screen and the PDF.
- CI for formatting, lints, tests, the minimum Rust version, UI checks, Playwright end-to-end tests,
  desktop builds on three platforms and the container image; tag-driven release builds.

[Unreleased]: https://github.com/lobojoel2003/Gallonbook/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/lobojoel2003/Gallonbook/releases/tag/v0.1.0
