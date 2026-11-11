//! Tests for the overview's order and its words.

use std::path::Path;

use crate::sessions::orb::Look;

use super::{Card, ago, ordered};

fn card(place: usize, look: Option<Look>) -> Card {
    Card {
        place,
        pid: 9000 + place,
        title: format!("session {place}"),
        folder: "shop".to_string(),
        look,
        progress: None,
        doing: String::new(),
        held: None,
    }
}

#[test]
fn what_waits_on_you_comes_first() {
    let cards = [
        card(0, None),
        card(1, Some(Look::Done)),
        card(2, Some(Look::Waiting)),
        card(3, Some(Look::Working(None))),
        card(4, Some(Look::Error)),
        card(5, Some(Look::Idle)),
    ];
    let order: Vec<usize> = ordered(&cards).iter().map(|card| card.place).collect();
    assert_eq!(order, vec![2, 3, 4, 1, 5, 0]);
}

#[test]
fn one_rank_keeps_the_workspaces_order() {
    let cards = [
        card(4, Some(Look::Working(None))),
        card(1, Some(Look::Working(None))),
        card(9, Some(Look::Working(None))),
    ];
    let order: Vec<usize> = ordered(&cards).iter().map(|card| card.place).collect();
    assert_eq!(order, vec![1, 4, 9]);
}

#[test]
fn a_card_wears_a_word_for_what_it_shows() {
    assert_eq!(card(0, Some(Look::Waiting)).state_word(), "Needs you");
    assert_eq!(
        card(0, Some(Look::Working(Some(40)))).state_word(),
        "Working"
    );
    assert_eq!(card(0, Some(Look::Error)).state_word(), "Error");
    assert_eq!(card(0, Some(Look::Done)).state_word(), "Done");
    assert_eq!(card(0, Some(Look::Idle)).state_word(), "Idle");
    assert_eq!(card(0, None).state_word(), "No report");
}

#[test]
fn a_duration_reads_in_its_own_unit() {
    assert_eq!(ago(0), "0s");
    assert_eq!(ago(59), "59s");
    assert_eq!(ago(60), "1m");
    assert_eq!(ago(3599), "59m");
    assert_eq!(ago(3600), "1h");
    assert_eq!(ago(86_400), "1d");
}

#[test]
fn a_folder_is_named_by_its_last_part() {
    assert_eq!(Card::folder_name(Path::new("/Users/x/shop")), "shop");
    assert_eq!(Card::folder_name(Path::new("")), "");
}
