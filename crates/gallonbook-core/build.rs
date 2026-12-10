//! Stamps version metadata into the binary: git commit, CI build number and
//! build date. CI sets `GALLONBOOK_BUILD_NUMBER` (the workflow run number) and
//! `GALLONBOOK_GIT_SHA`; local builds fall back to `git` and `0`.

use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    println!("cargo:rerun-if-env-changed=GALLONBOOK_BUILD_NUMBER");
    println!("cargo:rerun-if-env-changed=GALLONBOOK_GIT_SHA");
    println!("cargo:rerun-if-env-changed=GALLONBOOK_CHANNEL");
    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");
    println!("cargo:rerun-if-changed=../../.git/HEAD");
    println!("cargo:rerun-if-changed=../../.git/refs/heads");

    let sha = std::env::var("GALLONBOOK_GIT_SHA")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| {
            Command::new("git")
                .args(["rev-parse", "HEAD"])
                .output()
                .ok()
                .filter(|o| o.status.success())
                .and_then(|o| String::from_utf8(o.stdout).ok())
        })
        .map(|s| s.trim().chars().take(12).collect::<String>())
        .unwrap_or_else(|| "unknown".to_string());

    let build = std::env::var("GALLONBOOK_BUILD_NUMBER")
        .ok()
        .filter(|s| s.chars().all(|c| c.is_ascii_digit()) && !s.is_empty())
        .unwrap_or_else(|| "0".to_string());

    let channel = std::env::var("GALLONBOOK_CHANNEL")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "dev".to_string());

    let epoch = std::env::var("SOURCE_DATE_EPOCH")
        .ok()
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0)
        });

    println!("cargo:rustc-env=GALLONBOOK_GIT_SHA={sha}");
    println!("cargo:rustc-env=GALLONBOOK_BUILD_NUMBER={build}");
    println!("cargo:rustc-env=GALLONBOOK_CHANNEL={channel}");
    println!(
        "cargo:rustc-env=GALLONBOOK_BUILD_DATE={}",
        civil_date(epoch)
    );
}

/// Unix seconds to `YYYY-MM-DD` (UTC), without pulling a date crate into the build script.
fn civil_date(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    // Howard Hinnant's days_from_civil inverse.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}
