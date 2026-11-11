//! Tests for the Design window's templates.

use crate::{design::is_standard, themes};

#[test]
fn every_template_names_a_bundled_theme() {
    let offered = themes::all();
    assert!(!offered.is_empty());
    let mut ids: Vec<&str> = offered.iter().map(|theme| theme.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), offered.len(), "no two templates share a theme");
    assert!(offered.iter().all(|theme| !theme.name.is_empty()));
}

#[test]
fn the_shipped_theme_is_the_standard() {
    assert!(is_standard(themes::default_id()));
}

#[test]
fn any_other_theme_is_not_the_standard() {
    let other = themes::all()
        .iter()
        .map(|theme| theme.id)
        .find(|id| *id != themes::default_id());
    if let Some(other) = other {
        assert!(!is_standard(other));
    }
}
