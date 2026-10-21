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

/// The sigil's own beat: a critter's film steps at 160 ms.
pub const FRAME: Duration = Duration::from_millis(200);
/// How long a finished session gilds the sigil.
pub const FLARE: Duration = Duration::from_secs(2);

/// The sigil's box and its rings: the working and inner rings, then the finish's own.
const SIZE: f32 = 30.;
const MID: f32 = 15.;
const RING: f32 = 8.5;
const ALERT: f32 = 11.;
const OUTER: f32 = 13.;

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
        if crate::sessions::status::agent(session, cx).is_none() {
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
    pulse
}

/// The working slots lit at `frame`, nearest the beat's head first: `(slot, count, opacity)`.
fn work_slots(working: usize, frame: u64) -> Vec<(usize, usize, f32)> {
    let head = (frame % working.max(1) as u64) as usize;
    (0..working)
        .map(|back| {
            (
                (head + working - back) % working,
                working,
                1. - back as f32 * 0.6 / working as f32,
            )
        })
        .collect()
}

/// Whether the middle ring blinks now: waiting, or an error with no wait.
fn alert_on(waiting: bool, failed: bool, frame: u64, still: bool) -> bool {
    (waiting || failed) && (still || frame % 4 < 2)
}

/// The top-left corner of slot `i` of `count` on a ring, `radius` from the middle, turned by `offset`.
fn place(i: usize, count: usize, radius: f32, offset: f64) -> (f32, f32) {
    let angle = i as f64 * TAU / count as f64 + offset;
    (
        (MID as f64 + radius as f64 * angle.cos()) as f32 - 1.,
        (MID as f64 + radius as f64 * angle.sin()) as f32 - 1.,
    )
}

/// The terminal column's least width, so both side columns and it fit before the sigil shows.
const TERMINAL: f32 = 300.;

/// Whether the header has room for the sigil, the window's whole row of columns considered.
pub fn shown(viewport: f32, sessions: f32, panel: f32) -> bool {
    sessions >= 220. && viewport >= sessions + panel + TERMINAL
}

/// A 30-pixel sigil: the orb in the most pressing state, each signal on a ring of its own.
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
    // Frozen, the core holds its settled frame rather than the unsettled one it first showed.
    let (clock, began, frame) = if still {
        (since + Duration::from_secs(1), since, 0)
    } else {
        let frame = (now.saturating_duration_since(since).as_millis() / FRAME.as_millis()) as u64;
        (since + FRAME * frame as u32, since, frame)
    };
    let mut box_ = div()
        .relative()
        .size(px(SIZE))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(orb::lattice(look, color, clock, began));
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
    // A slot for each working agent, in the working color, even while another waits or fails.
    for (slot, count, opacity) in work_slots(pulse.working, frame) {
        box_ = dot(
            box_,
            place(slot, count, RING, TAU / (2. * count as f64)),
            2.,
            colors.info.opacity(opacity),
        );
    }
    if alert_on(pulse.waiting, pulse.failed, frame, still) {
        let color = if pulse.waiting {
            colors.warning
        } else {
            colors.danger
        };
        for slot in 0..4 {
            box_ = dot(box_, place(slot, 4, ALERT, 0.), 2., color);
        }
    }
    if let Some(at) = pulse.finished {
        let age = now.saturating_duration_since(at);
        let step = FRAME.as_millis() as u64;
        let age = Duration::from_millis(age.as_millis() as u64 / step * step);
        if age < FLARE {
            let fade = if still {
                0.6
            } else {
                1. - age.as_secs_f32() / FLARE.as_secs_f32()
            };
            for slot in 0..8 {
                box_ = dot(
                    box_,
                    place(slot, 8, OUTER, TAU / 16.),
                    2.,
                    colors.warning.opacity(fade),
                );
            }
        }
    }
    box_
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waiting_and_working_keep_their_own_layers() {
        let pulse = Pulse {
            working: 2,
            waiting: true,
            failed: false,
            since: None,
            finished: None,
        };
        assert_eq!(work_slots(pulse.working, 0).len(), 2, "work slots stay lit");
        assert_eq!(work_slots(9, 0).len(), 9, "every working agent gets a slot");
        assert!(
            work_slots(14, 0).iter().all(|(.., opacity)| *opacity > 0.),
            "every slot is still visible"
        );
        assert!(alert_on(pulse.waiting, pulse.failed, 0, false));
        let pulse = Pulse {
            failed: true,
            ..pulse
        };
        assert_eq!(work_slots(pulse.working, 3).len(), 2);
        assert!(alert_on(pulse.waiting, pulse.failed, 0, false));
        assert!(!alert_on(true, false, 2, false), "the blink rests");
        assert!(
            alert_on(true, false, 2, true),
            "and holds under reduced motion"
        );
    }

    #[test]
    fn the_sigil_needs_a_whole_row_of_columns() {
        assert!(shown(1272., 240., 320.), "a roomy window shows it");
        assert!(!shown(900., 220., 700.), "a squeezed row drops it");
        assert!(!shown(1200., 200., 320.), "a narrow column drops it");
        assert!(shown(900., 220., 0.), "a hidden right column takes no room");
    }

    #[test]
    fn the_finish_has_a_ring_of_its_own() {
        assert_ne!(
            place(1, 8, RING, TAU / 16.),
            place(1, 8, OUTER, TAU / 16.),
            "the gold does not cover the work slots"
        );
        let (x, y) = place(0, 8, OUTER, 0.);
        assert!(
            x >= 0. && y >= 0. && x + 2. <= SIZE && y + 2. <= SIZE,
            "inside the box"
        );
    }
}
