//! Tests for the layout map's parts.

use super::map::{Part, parts, standard};

#[test]
fn the_parts_stand_in_drawn_order() {
    let map = parts(true, true);
    assert_eq!(map.len(), 3);
    assert_eq!(map[0].0, Part::Sessions);
    assert_eq!(map[1].0, Part::Terminal);
    assert_eq!(map[2].0, Part::Panel);
    assert!(map.iter().all(|(_, visible)| *visible));
}

#[test]
fn a_hidden_part_is_dimmed_but_the_terminal_always_shows() {
    let map = parts(false, false);
    assert!(!map[0].1);
    assert!(map[1].1);
    assert!(!map[2].1);
}

#[test]
fn the_labels_name_the_parts() {
    assert_eq!(Part::Sessions.title(), "Sessions");
    assert_eq!(Part::Terminal.title(), "Terminal");
    assert_eq!(Part::Panel.title(), "Right panel");
    assert!(!Part::Panel.detail().is_empty());
}

#[test]
fn the_standard_layout_shows_both_sides() {
    assert_eq!(standard(), (true, true));
}
