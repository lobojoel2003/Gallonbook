//! Version and build metadata stamped in by `build.rs`.

use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct BuildInfo {
    /// Semantic version, from the workspace manifest.
    pub version: &'static str,
    /// CI run number (`0` for local builds).
    pub build: &'static str,
    /// Short git commit.
    pub commit: &'static str,
    /// UTC build date.
    pub date: &'static str,
    /// `release`, `edge` or `dev`.
    pub channel: &'static str,
}

pub fn get() -> BuildInfo {
    BuildInfo {
        version: env!("CARGO_PKG_VERSION"),
        build: env!("GALLONBOOK_BUILD_NUMBER"),
        commit: env!("GALLONBOOK_GIT_SHA"),
        date: env!("GALLONBOOK_BUILD_DATE"),
        channel: env!("GALLONBOOK_CHANNEL"),
    }
}

/// `0.1.0 (build 42, 1a2b3c4d5e6f, 2026-12-10)`
pub fn long_version() -> String {
    let b = get();
    format!(
        "{} (build {}, {}, {})",
        b.version, b.build, b.commit, b.date
    )
}
