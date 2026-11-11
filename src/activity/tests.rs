//! Tests for the activity dashboard's counting.

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use super::stats::{Kind, MAX, Sample, Span, ago, bars, push, summary, within};
use crate::{
    activity::{failed, kind},
    term::{Block, State, TerminalEvent},
};

fn at(seconds: u64, kind: Kind) -> Sample {
    Sample {
        at: Instant::now() - Duration::from_secs(seconds),
        kind,
    }
}

fn samples(now: Instant) -> Vec<Sample> {
    vec![
        Sample {
            at: now - Duration::from_secs(10),
            kind: Kind::Turn,
        },
        Sample {
            at: now - Duration::from_secs(20),
            kind: Kind::Command,
        },
        Sample {
            at: now - Duration::from_secs(30),
            kind: Kind::Failed,
        },
        Sample {
            at: now - Duration::from_secs(40),
            kind: Kind::Bell,
        },
    ]
}

#[test]
fn a_summary_counts_each_kind() {
    let now = Instant::now();
    let totals = summary(&samples(now), Span::All, now);
    assert_eq!(totals.turns, 1);
    assert_eq!(totals.commands, 1);
    assert_eq!(totals.failed, 1);
    assert_eq!(totals.bells, 1);
    assert_eq!(totals.folders, 0);
    assert_eq!(totals.exits, 0);
    assert_eq!(totals.total(), 4);
}

#[test]
fn a_span_drops_events_older_than_its_window() {
    let now = Instant::now();
    let old = at(2 * 24 * 3600, Kind::Turn);
    let fresh = at(60, Kind::Turn);
    assert_eq!(within(&[old, fresh], Span::Day, now).len(), 1);
    assert_eq!(within(&[old, fresh], Span::Week, now).len(), 2);
    assert_eq!(within(&[old, fresh], Span::All, now).len(), 2);
}

#[test]
fn bars_are_oldest_first_and_sum_to_the_events() {
    let now = Instant::now();
    let shown = samples(now);
    let counts = bars(&shown, Span::Day, now);
    assert_eq!(counts.len(), 24);
    assert_eq!(counts.iter().sum::<u64>(), 4);
    assert_eq!(counts[23], 4, "all four are in the newest hour");
    assert_eq!(counts[0], 0, "the oldest hour is empty");
}

#[test]
fn all_spreads_the_samples_own_age() {
    let now = Instant::now();
    let shown = vec![
        at(0, Kind::Turn),
        at(3600, Kind::Command),
        at(7200, Kind::Failed),
    ];
    let counts = bars(&shown, Span::All, now);
    assert_eq!(counts.len(), 12);
    assert_eq!(counts.iter().sum::<u64>(), 3);
}

#[test]
fn an_empty_history_gives_zero_bars() {
    let now = Instant::now();
    assert_eq!(bars(&[], Span::Day, now), vec![0u64; 24]);
    assert_eq!(summary(&[], Span::Day, now).total(), 0);
}

#[test]
fn past_the_cap_the_oldest_goes() {
    let mut kept = Vec::new();
    for n in 0..MAX + 5 {
        push(&mut kept, at(n as u64, Kind::Bell));
    }
    assert_eq!(kept.len(), MAX);
    assert!(kept.iter().all(|sample| sample.kind == Kind::Bell));
}

#[test]
fn ages_read_seconds_minutes_hours_then_days() {
    let now = Instant::now();
    assert_eq!(ago(now, now), "0s ago");
    assert_eq!(ago(now - Duration::from_secs(59), now), "59s ago");
    assert_eq!(ago(now - Duration::from_secs(60), now), "1m ago");
    assert_eq!(ago(now - Duration::from_secs(3600), now), "1h ago");
    assert_eq!(ago(now - Duration::from_secs(86400), now), "1d ago");
    assert_eq!(ago(now + Duration::from_secs(9), now), "0s ago");
}

#[test]
fn spans_name_their_ids_labels_and_units() {
    assert_eq!(Span::Day.id(), "day");
    assert_eq!(Span::Week.label(), "7 days");
    assert_eq!(Span::Month.unit(), "day");
    assert_eq!(Span::All.buckets(), 12);
    assert_eq!(Kind::Failed.label(), "Command failed");
}

fn block(ended: Option<i32>) -> Block {
    Block {
        number: 1,
        text: "cargo test".to_string(),
        ended,
        at: Instant::now(),
    }
}

#[test]
fn a_failure_is_a_nonzero_status() {
    assert!(!failed(&block(None)));
    assert!(!failed(&block(Some(0))));
    assert!(failed(&block(Some(2))));
}

#[test]
fn the_events_map_to_the_kind_the_chart_counts() {
    assert_eq!(
        kind(&TerminalEvent::Folder(PathBuf::from("/tmp/x"))),
        Some(Kind::Folder)
    );
    assert_eq!(kind(&TerminalEvent::Bell), Some(Kind::Bell));
    assert_eq!(
        kind(&TerminalEvent::Shows(Some(State::Working))),
        Some(Kind::Turn)
    );
    assert_eq!(kind(&TerminalEvent::Shows(Some(State::Done))), None);
    assert_eq!(kind(&TerminalEvent::Shows(None)), None);
    assert_eq!(kind(&TerminalEvent::Agent(None)), None);
    assert_eq!(kind(&TerminalEvent::Title("hi".into())), None);
    assert_eq!(
        kind(&TerminalEvent::Block(block(Some(0)))),
        Some(Kind::Command)
    );
    assert_eq!(
        kind(&TerminalEvent::Block(block(Some(3)))),
        Some(Kind::Failed)
    );
    assert_eq!(
        kind(&TerminalEvent::Block(block(None))),
        Some(Kind::Command)
    );
}
