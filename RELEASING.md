# Releasing Gallonbook

Gallonbook uses [Semantic Versioning](https://semver.org). One version covers the desktop app, the CLI, the sync
server and the UI.

| Bump | When |
| --- | --- |
| Patch `0.1.x` | Fixes that do not change stored data or the report layout |
| Minor `0.x.0` | New features, new event fields with defaults, form-layout updates |
| Major `x.0.0` | Incompatible changes to the book file, events or the sync protocol |

## Version and build numbers

- **Version**: `[workspace.package] version` in `Cargo.toml`. `package.json`, `package-lock.json` and
  `Cargo.lock` follow it; the desktop bundle inherits it from the `gallonbook-desktop` crate.
  `node scripts/version.mjs check` fails CI if anything disagrees, and the release workflow fails if the tag
  disagrees.
- **Build number**: the GitHub Actions run number (`GALLONBOOK_BUILD_NUMBER`), stamped with the commit
  (`GALLONBOOK_GIT_SHA`), channel (`edge` from CI, `release` from tags, `dev` locally) and build date. Run
  `gallonbook version`, open **Setup → About**, query the sync server's `/v1/info`, or read the PDF footer.

## Cutting a release

```bash
git switch main && git pull
node scripts/version.mjs set 0.2.0          # updates every manifest and lockfile
$EDITOR CHANGELOG.md                         # move Unreleased items under "## [0.2.0] - YYYY-MM-DD"
git commit -am "Release 0.2.0"
git tag -a v0.2.0 -m "Gallonbook 0.2.0"
git push origin main v0.2.0
```

The [release workflow](.github/workflows/release.yml) then:

1. checks that every manifest says `0.2.0`,
2. creates a draft GitHub release with the `## [0.2.0]` changelog section as its notes,
3. builds desktop installers (Windows `.msi`/`.exe`, macOS `.dmg` for Apple silicon and Intel, Linux
   `.deb`/`.rpm`/`.AppImage`),
4. builds `gallonbook` and `gallonbook-sync` for five targets, smoke-tests them, and uploads archives,
5. pushes `ghcr.io/lobojoel2003/gallonbook-sync:0.2.0`, `:0.2` and `:latest` for amd64 and arm64,
6. uploads `SHA256SUMS.txt` and publishes the release.

Tags with a suffix (`v0.2.0-rc.1`) become pre-releases and do not move `latest`.

You can also release without pushing a tag yourself: on GitHub, open **Actions → Release → Run workflow**, pick
`main` and enter the tag (for example `v0.2.0`). The workflow checks the versions, creates the tag on that branch
and continues as above. Running it with an existing tag rebuilds that release (for example after a runner
failure).
