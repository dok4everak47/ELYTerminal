//! The sessions column's sigil: what the window's agents are doing, at one beat.

use std::{
    f64::consts::TAU,
    time::{Duration, Instant},
};

use ely_gpui_component::theme::ActiveTheme;
use gpui::{App, Div, ParentElement, Styled, div, px};

use crate::sessions::{
    Session,
    orb::{self, Look},
};

/// How long a finished session flares the sigil.
pub const FLARE: Duration = Duration::from_secs(2);

/// What the window's sessions are doing.
#[derive(Clone, Copy, Default)]
pub struct Pulse {
    pub working: usize,
    pub waiting: bool,
    /// When the earliest working or waiting look began, for the core's beat.
    since: Option<Instant>,
    /// The latest finish that still flares.
    finished: Option<Instant>,
}

/// Counts the sessions that work or wait, and the finish still fresh.
pub fn pulse(sessions: &[Session], now: Instant) -> Pulse {
    let mut pulse = Pulse::default();
    for session in sessions {
        let Some((look, since)) = session.look else {
            continue;
        };
        match look {
            Look::Working(_) => {
                pulse.working += 1;
                pulse.since = Some(pulse.since.map_or(since, |start| start.min(since)));
            }
            Look::Waiting => {
                pulse.waiting = true;
                pulse.since = Some(pulse.since.map_or(since, |start| start.min(since)));
            }
            Look::Done if now.saturating_duration_since(since) < FLARE => {
                pulse.finished = Some(pulse.finished.map_or(since, |at| at.max(since)));
            }
            _ => {}
        }
    }
    pulse.working = pulse.working.min(6);
    pulse
}

/// A 24-pixel sigil: the orb at its heart, what the window's agents do around it.
pub fn sigil(pulse: Pulse, now: Instant, cx: &App) -> Div {
    let colors = &cx.theme().colors;
    let (look, color) = if pulse.working > 0 {
        (Look::Working(None), colors.info)
    } else if pulse.waiting {
        (Look::Waiting, colors.warning)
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
    if pulse.working > 0 {
        let turns = now.saturating_duration_since(since).as_secs_f64() * 1.6;
        for i in 0..pulse.working {
            for trail in 0..3 {
                let raw = turns * TAU + i as f64 * TAU / pulse.working as f64 - trail as f64 * 0.2;
                // Stepped like pixels, not eased.
                let angle = (raw / (TAU / 32.)).floor() * (TAU / 32.);
                let (x, y) = (12. + 9.5 * angle.cos(), 12. + 9.5 * angle.sin());
                box_ = box_.child(
                    div()
                        .absolute()
                        .left(px((x - 1.) as f32))
                        .top(px((y - 1.) as f32))
                        .size(px(2.))
                        .bg(color.opacity(1. - trail as f32 * 0.3)),
                );
            }
        }
    }
    if pulse.waiting {
        for (dx, dy) in [(0., -11.), (11., 0.), (0., 11.), (-11., 0.)] {
            box_ = box_.child(
                div()
                    .absolute()
                    .left(px((11. + dx) as f32))
                    .top(px((11. + dy) as f32))
                    .size(px(2.))
                    .bg(colors.warning),
            );
        }
    }
    if let Some(at) = pulse.finished {
        let age = now.saturating_duration_since(at).as_secs_f32();
        if age < FLARE.as_secs_f32() {
            let progress = age / FLARE.as_secs_f32();
            let side = 8. + progress * 14.;
            box_ = box_.child(
                div()
                    .absolute()
                    .left(px(12. - side / 2.))
                    .top(px(12. - side / 2.))
                    .size(px(side))
                    .rounded_full()
                    .border_2()
                    .border_color(colors.success.opacity(1. - progress)),
            );
        }
    }
    box_
}
