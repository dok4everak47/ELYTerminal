//! Tests for the blocks panel's pure logic.

use std::time::{Duration, Instant};

use super::{Entry, Filter, ago, failed, select};
use crate::term::Block;

fn block(session: u64, text: &str, ended: Option<i32>, age: u64) -> Entry {
    Entry {
        session,
        block: Block {
            number: age as u32,
            text: text.to_string(),
            ended,
            at: Instant::now(),
        },
    }
}

#[test]
fn a_failure_is_a_status_but_not_zero_or_unknown() {
    let now = Instant::now();
    let make = |ended| Block {
        number: 1,
        text: String::new(),
        ended,
        at: now,
    };
    assert!(!failed(&make(None)));
    assert!(!failed(&make(Some(0))));
    assert!(failed(&make(Some(1))));
}

#[test]
fn time_ago_uses_seconds_minutes_then_hours() {
    let now = Instant::now();
    assert_eq!(ago(now, now), "0s ago");
    assert_eq!(ago(now - Duration::from_secs(59), now), "59s ago");
    assert_eq!(ago(now - Duration::from_secs(60), now), "1m ago");
    assert_eq!(ago(now - Duration::from_secs(3600), now), "1h ago");
    assert_eq!(ago(now + Duration::from_secs(9), now), "0s ago");
}

#[test]
fn only_the_shown_sessions_commands_appear() {
    let entries = vec![
        block(1, "git status", Some(0), 1),
        block(2, "cargo test", Some(1), 2),
    ];
    let shown = select(&entries, Some(1), Filter::All, "");
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].text, "git status");
    assert!(select(&entries, None, Filter::All, "").is_empty());
}

#[test]
fn the_failed_filter_keeps_only_nonzero_statuses() {
    let entries = vec![
        block(1, "ok", Some(0), 1),
        block(1, "broken", Some(2), 2),
        block(1, "unknown", None, 3),
    ];
    let shown = select(&entries, Some(1), Filter::Failed, "");
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].text, "broken");
}

#[test]
fn search_is_case_insensitive_and_newest_first() {
    let entries = vec![
        block(1, "Cargo Test", Some(0), 1),
        block(1, "cargo build", Some(0), 2),
        block(1, "git status", Some(0), 3),
    ];
    let shown = select(&entries, Some(1), Filter::All, "CARGO");
    assert_eq!(shown.len(), 2);
    assert_eq!(shown[0].text, "cargo build");
}
