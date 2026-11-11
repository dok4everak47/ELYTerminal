//! Tests for the About window's version link and credits.

use super::{CREDITS, HIGHLIGHTS, release_url};

#[test]
fn a_stable_version_has_release_notes() {
    let url = release_url("0.1.5").expect("a stable version");
    assert!(url.ends_with("/releases/tag/v0.1.5"), "{url}");
}

#[test]
fn a_prerelease_or_commit_has_no_release_notes() {
    assert!(release_url("0.1.5-beta").is_none());
    assert!(release_url("a1b2c3d").is_none());
    assert!(release_url("1.0").is_none());
    assert!(release_url("1.0.x").is_none());
    assert!(release_url("").is_none());
    assert!(release_url("1.2.3.4").is_none());
}

#[test]
fn every_credit_names_its_license_and_source() {
    assert_eq!(CREDITS.len(), 7);
    for credit in CREDITS {
        assert!(!credit.name.is_empty());
        assert!(!credit.license.is_empty());
        assert!(credit.url.starts_with("https://"), "{}", credit.name);
    }
}

#[test]
fn the_highlights_are_six_and_each_names_a_piece() {
    assert_eq!(HIGHLIGHTS.len(), 6);
    for (title, body) in HIGHLIGHTS {
        assert!(!title.is_empty());
        assert!(!body.is_empty());
    }
}
