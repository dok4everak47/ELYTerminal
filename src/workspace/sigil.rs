//! The sessions column's sigil: what the window's agents are doing, at one beat.

use std::{
    f64::consts::TAU,
    time::{Duration, Instant},
};

use ely_gpui_component::theme::ActiveTheme;
use gpui::{App, Div, Hsla, ParentElement, Styled, div, px};

use crate::sessions::{
    Session,
    orb::{self, Look},
};

/// The sigil's beat, shared with the critters.
pub const FRAME: Duration = Duration::from_millis(200);
/// How long a finished session gilds the sigil.
pub const FLARE: Duration = Duration::from_secs(2);

/// What the window's sessions are doing.
#[derive(Clone, Copy, Default)]
pub struct Pulse {
    pub working: usize,
    pub waiting: bool,
    pub failed: bool,
    /// When the earliest look the core shows began.
    since: Option<Instant>,
    /// The latest finish that still gilds the ring.
    finished: Option<Instant>,
}

/// Counts the agent sessions that work, wait or failed, and the finish still fresh.
pub fn pulse(sessions: &[Session], now: Instant, cx: &App) -> Pulse {
    let mut pulse = Pulse::default();
    for session in sessions {
        if session.terminal.read(cx).agent.is_none() {
            continue;
        }
        let Some((look, since)) = session.look else {
            continue;
        };
        match look {
            Look::Waiting => {
                pulse.waiting = true;
                pulse.since = Some(pulse.since.map_or(since, |start| start.min(since)));
            }
            Look::Error => {
                pulse.failed = true;
                pulse.since = Some(pulse.since.map_or(since, |start| start.min(since)));
            }
            Look::Working(_) => {
                pulse.working += 1;
                pulse.since = Some(pulse.since.map_or(since, |start| start.min(since)));
            }
            Look::Done if now.saturating_duration_since(since) < FLARE => {
                pulse.finished = Some(pulse.finished.map_or(since, |at| at.max(since)));
            }
            _ => {}
        }
    }
    pulse.working = pulse.working.min(8);
    pulse
}

/// A 24-pixel sigil: the orb at its heart in the most pressing state, eight fixed slots speaking for the agents.
pub fn sigil(pulse: Pulse, now: Instant, still: bool, cx: &App) -> Div {
    let colors = &cx.theme().colors;
    let (look, color) = if pulse.waiting {
        (Look::Waiting, colors.warning)
    } else if pulse.failed {
        (Look::Error, colors.danger)
    } else if pulse.working > 0 {
        (Look::Working(None), colors.info)
    } else {
        (Look::Idle, colors.fg_muted)
    };
    let since = pulse.since.unwrap_or_else(|| now - Duration::from_secs(1));
    let mut box_ = div()
        .relative()
        .size(px(24.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(orb::lattice(look, color, now, since));
    let frame = if still {
        0
    } else {
        (now.saturating_duration_since(since).as_millis() / FRAME.as_millis()) as u64
    };
    let slots: Vec<(f32, f32)> = (0..8)
        .map(|i| {
            let angle = i as f64 * TAU / 8.;
            (
                (12. + 9.5 * angle.cos()) as f32 - 1.,
                (12. + 9.5 * angle.sin()) as f32 - 1.,
            )
        })
        .collect();
    fn dot(box_: Div, at: (f32, f32), side: f32, color: Hsla) -> Div {
        box_.child(
            div()
                .absolute()
                .left(px(at.0))
                .top(px(at.1))
                .size(px(side))
                .rounded_full()
                .bg(color),
        )
    }
    if pulse.waiting {
        if still || frame % 4 < 2 {
            for at in &slots {
                box_ = dot(box_, *at, 2., colors.warning);
            }
        }
    } else if pulse.failed {
        if still || frame % 4 < 2 {
            for at in slots.iter().step_by(2) {
                box_ = dot(box_, *at, 2., colors.danger);
            }
        }
    } else if pulse.working > 0 {
        // The slots nearest the beat's head light, fading back along the ring.
        let head = (frame % 8) as usize;
        for (i, at) in slots.iter().enumerate() {
            let back = (head + 8 - i) % 8;
            if back < pulse.working {
                box_ = dot(box_, *at, 2., color.opacity(1. - back as f32 * 0.12));
            }
        }
    }
    if let Some(at) = pulse.finished {
        let age = now.saturating_duration_since(at);
        if age < FLARE {
            let fade = 1. - age.as_secs_f32() / FLARE.as_secs_f32();
            for slot in &slots {
                box_ = dot(box_, *slot, 2.5, colors.warning.opacity(fade));
            }
        }
    }
    box_
}
