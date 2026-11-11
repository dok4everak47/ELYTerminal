//! Agent activity, counted from the terminal events the app already hears.

use std::time::{Duration, Instant};

/// What one event counts as, as the dashboard names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A turn started: the session's state turned to working.
    Turn,
    /// A command ended successfully.
    Command,
    /// A command ended with a nonzero status.
    Failed,
    /// A bell, in a hidden session or shown.
    Bell,
    /// The shell reported its folder.
    Folder,
    /// A session's program ended.
    Exit,
}

impl Kind {
    /// The word the recent list shows.
    pub fn label(self) -> &'static str {
        match self {
            Self::Turn => "Turn started",
            Self::Command => "Command finished",
            Self::Failed => "Command failed",
            Self::Bell => "Bell",
            Self::Folder => "Folder reported",
            Self::Exit => "Session ended",
        }
    }
}

/// One event, with when it happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sample {
    pub at: Instant,
    pub kind: Kind,
}

/// How far back the dashboard looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Span {
    #[default]
    Day,
    Week,
    Month,
    All,
}

impl Span {
    pub fn id(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
            Self::All => "all",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Day => "24 hours",
            Self::Week => "7 days",
            Self::Month => "30 days",
            Self::All => "All",
        }
    }

    /// How far back a sample may be; none for All.
    fn window(self) -> Option<Duration> {
        match self {
            Self::Day => Some(Duration::from_secs(24 * 3600)),
            Self::Week => Some(Duration::from_secs(7 * 24 * 3600)),
            Self::Month => Some(Duration::from_secs(30 * 24 * 3600)),
            Self::All => None,
        }
    }

    /// How many bars the chart draws.
    pub fn buckets(self) -> usize {
        match self {
            Self::Day => 24,
            Self::Week => 7,
            Self::Month => 30,
            Self::All => 12,
        }
    }

    /// The word one bar stands for.
    pub fn unit(self) -> &'static str {
        match self {
            Self::Day => "hour",
            Self::Week | Self::Month => "day",
            Self::All => "span",
        }
    }
}

/// The numbers above the chart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub turns: u64,
    pub commands: u64,
    pub failed: u64,
    pub bells: u64,
    pub folders: u64,
    pub exits: u64,
}

impl Summary {
    /// All the events the span holds.
    pub fn total(self) -> u64 {
        self.turns + self.commands + self.failed + self.bells + self.folders + self.exits
    }

    fn add(&mut self, kind: Kind) {
        match kind {
            Kind::Turn => self.turns += 1,
            Kind::Command => self.commands += 1,
            Kind::Failed => self.failed += 1,
            Kind::Bell => self.bells += 1,
            Kind::Folder => self.folders += 1,
            Kind::Exit => self.exits += 1,
        }
    }
}

/// The most samples kept; past it the oldest goes.
pub const MAX: usize = 5000;

/// Adds a sample, keeping the list at MAX.
pub fn push(samples: &mut Vec<Sample>, sample: Sample) {
    samples.push(sample);
    if samples.len() > MAX {
        samples.drain(..samples.len() - MAX);
    }
}

/// The samples inside `span`, oldest first.
pub fn within(samples: &[Sample], span: Span, now: Instant) -> Vec<Sample> {
    samples
        .iter()
        .copied()
        .filter(|sample| {
            span.window()
                .is_none_or(|window| now.saturating_duration_since(sample.at) <= window)
        })
        .collect()
}

/// Counts the samples inside `span`.
pub fn summary(samples: &[Sample], span: Span, now: Instant) -> Summary {
    let mut out = Summary::default();
    for sample in within(samples, span, now) {
        out.add(sample.kind);
    }
    out
}

/// One count per bar, oldest first; All spreads the samples' own age across its bars.
pub fn bars(samples: &[Sample], span: Span, now: Instant) -> Vec<u64> {
    let shown = within(samples, span, now);
    let count = span.buckets();
    let mut out = vec![0u64; count];
    if shown.is_empty() {
        return out;
    }
    let window = match span.window() {
        Some(window) => window,
        None => {
            let oldest = shown.iter().map(|sample| sample.at).min().unwrap_or(now);
            now.saturating_duration_since(oldest)
                .max(Duration::from_secs(1))
        }
    };
    let step = window.as_secs_f64() / count as f64;
    for sample in shown {
        let age = now.saturating_duration_since(sample.at).as_secs_f64();
        let back = (age / step).floor() as usize;
        let at = count.saturating_sub(1 + back);
        out[at] += 1;
    }
    out
}

/// How long ago a sample was, in the words the recent list shows.
pub fn ago(at: Instant, now: Instant) -> String {
    let seconds = now.saturating_duration_since(at).as_secs();
    match seconds {
        0..=59 => format!("{seconds}s ago"),
        60..=3599 => format!("{}m ago", seconds / 60),
        3600..=86399 => format!("{}h ago", seconds / 3600),
        _ => format!("{}d ago", seconds / 86400),
    }
}
