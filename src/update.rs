//! "A new version is out": once per launch, in the background, asks GitHub for the latest
//! release and compares it with this build's version. The title screen shows the result and
//! opens the release page; the player downloads the new installer from there and runs it over
//! the old install (saves live in the user's data folder, so they survive).
//!
//! The request goes through the system's `curl` (Windows 10+, macOS and Linux desktops all
//! have it), so the game needs no HTTP/TLS library. Any failure (offline, no curl, private
//! repo, rate limit) just means no notice. Settings > Gameplay > "Check for updates" turns it
//! off. Debug hook: LF_UPDATE=<version> pretends that version is out.

use std::process::Stdio;
use std::sync::{Arc, Mutex};

const API_URL: &str = "https://api.github.com/repos/thePanda-X/lanternfall/releases/latest";
/// Where the notice sends the player if the release didn't name its own page.
pub const RELEASES_URL: &str = "https://github.com/thePanda-X/lanternfall/releases/latest";

/// A newer release than this build.
#[derive(Clone, Debug, PartialEq)]
pub struct Update {
    /// Without the leading "v", e.g. "0.2.0".
    pub version: String,
    /// The release's web page.
    pub url: String,
}

/// Starts the check; `slot` gets the newer release, if there is one.
pub fn spawn_check(slot: &Arc<Mutex<Option<Update>>>) {
    let slot = slot.clone();
    std::thread::spawn(move || {
        let found = match std::env::var("LF_UPDATE") {
            Ok(v) => Some(Update { version: v.trim_start_matches('v').into(), url: RELEASES_URL.into() }),
            Err(_) => latest(),
        };
        match &found {
            Some(u) => crate::log::info(&format!("update available: {} ({})", u.version, u.url)),
            None => crate::log::info("no update found"),
        }
        *slot.lock().unwrap() = found;
    });
}

fn latest() -> Option<Update> {
    let out = crate::runner::command("curl")
        .args(["-fsSL", "--max-time", "10", "-H", "Accept: application/vnd.github+json", "-A", "Lanternfall", API_URL])
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .output();
    match out {
        Ok(o) if o.status.success() => parse(&o.stdout, env!("CARGO_PKG_VERSION")),
        Ok(o) => {
            crate::log::info(&format!("update check failed: {}", String::from_utf8_lossy(&o.stderr).trim()));
            None
        }
        Err(e) => {
            crate::log::info(&format!("update check skipped (curl: {e})"));
            None
        }
    }
}

/// The update in a GitHub "latest release" JSON reply, if it's newer than `current`.
fn parse(json: &[u8], current: &str) -> Option<Update> {
    let v: serde_json::Value = serde_json::from_slice(json).ok()?;
    if v["draft"].as_bool() == Some(true) || v["prerelease"].as_bool() == Some(true) {
        return None;
    }
    let version = v["tag_name"].as_str()?.trim_start_matches('v');
    if !newer(version, current) {
        return None;
    }
    // Only ever open a GitHub page from here.
    let url = v["html_url"].as_str().filter(|u| u.starts_with("https://github.com/")).unwrap_or(RELEASES_URL);
    Some(Update { version: version.into(), url: url.into() })
}

/// (numbers, is a pre-release) for "1.2.3", "1.2.3-beta.1" or "1.2.3+build".
fn split(v: &str) -> Option<(Vec<u64>, bool)> {
    let (core, pre) = match v.find(['-', '+']) {
        Some(i) => (&v[..i], v[i..].starts_with('-')),
        None => (v, false),
    };
    let nums = core.split('.').map(|n| n.parse().ok()).collect::<Option<Vec<u64>>>()?;
    Some((nums, pre))
}

/// Whether version `a` is newer than `b` (semver-style; unparseable versions never are).
fn newer(a: &str, b: &str) -> bool {
    let (Some((mut x, xpre)), Some((mut y, ypre))) = (split(a), split(b)) else { return false };
    let n = x.len().max(y.len());
    x.resize(n, 0);
    y.resize(n, 0);
    match x.cmp(&y) {
        std::cmp::Ordering::Equal => ypre && !xpre,
        o => o.is_gt(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(newer("0.2.0", "0.1.0"));
        assert!(newer("0.10.0", "0.9.3"));
        assert!(newer("1.0", "0.9.9"));
        assert!(newer("0.1.0", "0.1.0-beta.2"));
        assert!(!newer("0.1.0", "0.1.0"));
        assert!(!newer("0.1.0", "0.1"));
        assert!(!newer("0.1.0", "0.2.0"));
        assert!(!newer("0.2.0-rc.1", "0.2.0"));
        assert!(!newer("nightly", "0.1.0"));
    }

    #[test]
    fn reads_github_reply() {
        let reply = br#"{"tag_name":"v0.3.1","html_url":"https://github.com/thePanda-X/lanternfall/releases/tag/v0.3.1","draft":false,"prerelease":false}"#;
        assert_eq!(
            parse(reply, "0.3.0"),
            Some(Update { version: "0.3.1".into(), url: "https://github.com/thePanda-X/lanternfall/releases/tag/v0.3.1".into() })
        );
        assert_eq!(parse(reply, "0.3.1"), None);
        let pre = br#"{"tag_name":"v9.0.0-beta","html_url":"https://github.com/x","prerelease":true}"#;
        assert_eq!(parse(pre, "0.1.0"), None);
        let elsewhere = br#"{"tag_name":"v9.0.0","html_url":"https://evil.example/"}"#;
        assert_eq!(parse(elsewhere, "0.1.0").unwrap().url, RELEASES_URL);
        assert_eq!(parse(b"not json", "0.1.0"), None);
    }
}
