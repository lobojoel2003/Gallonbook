# Security policy

## Supported versions

Security fixes go into the latest release. Please update before reporting.

## Reporting a vulnerability

Please report vulnerabilities privately through GitHub:
**Security → Report a vulnerability** on <https://github.com/lobojoel2003/Gallonbook/security/advisories/new>.
Do not open a public issue. Include the version (`gallonbook version`), what you found and how to reproduce it.
You can expect an acknowledgement within a week.

## Scope and design notes

- **The book file** (`book.gallonbook`) is an unencrypted SQLite database. Protect it like any business
  record: disk encryption and backups.
- **`gallonbook serve`** listens on `127.0.0.1` by default. It refuses to listen on other addresses without a
  token of at least 12 characters, compares tokens in constant time, serves static files from a jailed
  directory, and does not expose methods that write files on the server. Use it on a trusted network, or
  behind TLS.
- **`gallonbook-sync`** stores only SHA-256 hashes of tokens; each token is bound to one book. It never
  interprets event bodies. Run it behind TLS (see [docs/SYNC.md](docs/SYNC.md)). Anyone with a book's token can
  read and append to that book's history.
- **Desktop app**: the UI runs with a strict content security policy and talks to the core through a single
  IPC command; it can open a save dialog and open saved PDF files, nothing else.
