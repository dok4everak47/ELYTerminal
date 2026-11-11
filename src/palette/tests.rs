//! Tests for the palette's matching and selection.

use super::matching::{filter, move_selection};

fn commands() -> Vec<(&'static str, &'static str)> {
    vec![
        ("Sessions", "New session"),
        ("Sessions", "Close session"),
        ("Edit", "Copy"),
        ("Edit", "Paste"),
        ("View", "Toggle sessions"),
        ("View", "Bigger"),
    ]
}

#[test]
fn a_name_matches_only_when_letters_come_in_order() {
    let names = [("Edit", "abc")];
    assert_eq!(filter(&names, "ac"), vec![0]);
    assert_eq!(filter(&names, "ca"), Vec::<usize>::new());
}

#[test]
fn matching_ignores_case() {
    assert_eq!(filter(&commands(), "NEW"), vec![0]);
}

#[test]
fn an_empty_query_keeps_every_command_in_order() {
    assert_eq!(filter(&commands(), ""), vec![0, 1, 2, 3, 4, 5]);
}

#[test]
fn a_prefix_outranks_a_later_match() {
    let names = [("Edit", "Copy"), ("Edit", "Escape copy")];
    assert_eq!(filter(&names, "c"), vec![0, 1]);
}

#[test]
fn groups_keep_the_order_they_first_appear_in() {
    let hits = filter(&commands(), "s");
    let ranks: Vec<usize> = hits
        .iter()
        .map(|at| {
            ["Sessions", "Edit", "View"]
                .iter()
                .position(|group| *group == commands()[*at].0)
                .unwrap()
        })
        .collect();
    assert!(ranks.windows(2).all(|pair| pair[0] <= pair[1]), "{ranks:?}");
}

#[test]
fn nothing_matches_a_query_no_name_holds() {
    assert_eq!(filter(&commands(), "zz"), Vec::<usize>::new());
}

#[test]
fn selection_clamps_at_both_ends() {
    assert_eq!(move_selection(Some(0), 3, -1), Some(0));
    assert_eq!(move_selection(Some(2), 3, 1), Some(2));
    assert_eq!(move_selection(Some(1), 3, 1), Some(2));
}

#[test]
fn selection_starts_at_the_end_for_up_and_the_start_for_down() {
    assert_eq!(move_selection(None, 3, 1), Some(0));
    assert_eq!(move_selection(None, 3, -1), Some(2));
    assert_eq!(move_selection(None, 0, 1), None);
}
