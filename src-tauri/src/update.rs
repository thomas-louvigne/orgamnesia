//! New versions of the app (Tauri's updater): the `latest.json` of the latest
//! GitHub release says the version, the package of each system with its
//! signature, and the notes of every version (`packaging/release/changelog.py`).

use orgamnesia_core::VersionNotes;

/// `1.2.3` as numbers, to compare versions; `None` when it isn't one.
fn numbers(version: &str) -> Option<(u64, u64, u64)> {
    let mut n = version.trim().trim_start_matches('v').split('.').map(|p| p.parse::<u64>().ok());
    Some((n.next()??, n.next()??, n.next()??))
}

/// The notes of the versions after `current` up to `new`, newest first, from the
/// `changelog` field of `latest.json` (anything else: none).
pub fn notes_between(changelog: &serde_json::Value, current: &str, new: &str) -> Vec<VersionNotes> {
    let (Some(from), Some(to)) = (numbers(current), numbers(new)) else { return vec![] };
    let mut notes: Vec<VersionNotes> = serde_json::from_value::<Vec<VersionNotes>>(changelog.clone()).unwrap_or_default()
        .into_iter()
        .filter(|n| numbers(&n.version).is_some_and(|v| v > from && v <= to))
        .collect();
    notes.sort_by_key(|n| std::cmp::Reverse(numbers(&n.version)));
    notes
}

/// The app can replace itself with the new version: an installer or a package
/// the updater knows (Windows, macOS, AppImage, .deb). A program installed by
/// another package manager (Arch's, Flathub) is only told about the new version.
pub fn can_install() -> bool {
    if orgamnesia_core::Package::current() != orgamnesia_core::Package::None { return false; }
    if cfg!(target_os = "linux") { tauri::utils::platform::bundle_type().is_some() } else { true }
}

/// The AUR's answer about the package its helpers install (`AUR_COMMAND` of the window).
const AUR_INFO_URL: &str = "https://aur.archlinux.org/rpc/v5/info?arg[]=orgamnesia-bin";

/// The version of the package in the AUR's answer: `1.10.3` of `1.10.3-1`.
fn aur_version(answer: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(answer).ok()?;
    let version = json["results"][0]["Version"].as_str()?;
    Some(version.split('-').next()?.to_string())
}

/// Whether the AUR package is at `version` or later: asked to the AUR, a no
/// when it can't be (offline, no answer). A release is on GitHub before the AUR
/// packages are updated: its new version is not offered until then.
pub fn aur_has(version: &str) -> bool {
    // shortcut: curl comes with pacman on every Arch, so no HTTP client is added for one request
    let answer = std::process::Command::new("curl").args(["-sf", "--max-time", "10", AUR_INFO_URL]).output();
    let aur = answer.ok().and_then(|o| aur_version(&String::from_utf8_lossy(&o.stdout)));
    aur.is_some_and(|aur| at_least(&aur, version))
}

/// `version` is `wanted` or later (both versions).
fn at_least(version: &str, wanted: &str) -> bool {
    matches!((numbers(version), numbers(wanted)), (Some(v), Some(w)) if v >= w)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_aur_has_caught_up_or_not() {
        let answer = r#"{"resultcount":1,"results":[{"Name":"orgamnesia-bin","Version":"1.10.3-1"}],"type":"multiinfo","version":5}"#;
        assert_eq!(aur_version(answer).as_deref(), Some("1.10.3"));
        assert_eq!(aur_version(r#"{"resultcount":0,"results":[]}"#), None);
        assert_eq!(aur_version("<html>"), None);
        assert!(at_least("1.10.3", "1.10.3") && at_least("1.11.0", "1.10.3"));
        assert!(!at_least("1.10.3", "1.11.0") && !at_least("?", "1.11.0"));
    }

    #[test]
    fn notes_since_the_running_version() {
        let changelog = serde_json::json!([
            { "version": "0.22.0", "date": "2026-11-02", "en": ["C"], "fr": ["C fr"] },
            { "version": "0.21.0", "en": ["B"] },
            { "version": "0.20.0", "en": ["A"] },
        ]);
        let got = notes_between(&changelog, "0.20.0", "0.22.0");
        assert_eq!(got.iter().map(|n| n.version.as_str()).collect::<Vec<_>>(), ["0.22.0", "0.21.0"]);
        assert_eq!((got[0].fr.clone(), got[1].fr.clone()), (vec!["C fr".to_string()], vec![]));
        assert!(notes_between(&changelog, "0.22.0", "0.22.0").is_empty());
        assert!(notes_between(&serde_json::json!("old"), "0.20.0", "0.22.0").is_empty());
        assert_eq!(numbers("v0.10.2"), Some((0, 10, 2)));
        assert!(numbers("0.10") .is_none());
    }
}
