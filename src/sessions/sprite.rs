//! The agent in a session's row: a pixel critter whose mood is what its session is doing.

use std::time::Duration;

use ely_gpui_component::theme::{ActiveTheme, Radius};
use gpui::{
    AnyElement, App, Bounds, Hsla, IntoElement, ParentElement, Styled, Window, canvas, div, point,
    px, size,
};

use super::orb::Look;
use crate::term::{Agent, Record};

/// One step of the critter's film, and how long a finished one celebrates.
const FRAME: f64 = 0.16;
const CELEBRATE: Duration = Duration::from_secs(6);

/// What the critter looks like it is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Idle,
    Thinking,
    Reading,
    Editing,
    Running,
    Waiting,
    Celebrating,
    Failed,
}

impl Mood {
    /// The mood `look`, `elapsed` after it began, takes from the shown record.
    pub fn of(look: Look, elapsed: Duration, record: Option<&Record>) -> Self {
        match look {
            Look::Waiting => Mood::Waiting,
            Look::Error => Mood::Failed,
            Look::Done if elapsed < CELEBRATE => Mood::Celebrating,
            Look::Done | Look::Idle => Mood::Idle,
            Look::Working(_) => match tool(record) {
                "Read" | "Grep" | "Glob" | "LS" | "NotebookRead" | "WebFetch" | "WebSearch"
                | "ToolSearch" | "web_search" => Mood::Reading,
                "Edit" | "Write" | "MultiEdit" | "NotebookEdit" | "apply_patch" => Mood::Editing,
                "Bash" | "BashOutput" | "exec_command" | "shell" | "local_shell" => Mood::Running,
                _ => Mood::Thinking,
            },
        }
    }

    /// Whether a shown critter redraws at each step; a settled one holds still.
    pub fn moves(self) -> bool {
        self != Mood::Idle
    }

    fn frame(self, elapsed: Duration) -> u64 {
        (elapsed.as_secs_f64() / FRAME) as u64
    }

    fn loop_len(self) -> u64 {
        match self {
            Mood::Reading => 24,
            Mood::Thinking => 48,
            Mood::Editing => 10,
            Mood::Running => 6,
            Mood::Waiting => 12,
            Mood::Celebrating => 40,
            Mood::Failed => 120,
            Mood::Idle => 1,
        }
    }
}

/// The first word of the shown record's message: the tool a hook named.
fn tool(record: Option<&Record>) -> &str {
    let msg = record
        .and_then(|record| record.msg.as_deref())
        .unwrap_or_default();
    msg.split(':').next().unwrap_or_default().trim()
}

/// Where the critter's eyes look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Eyes {
    Center,
    Left,
    Right,
    Closed,
}

fn eyes(mood: Mood, frame: u64) -> Eyes {
    match mood {
        Mood::Reading => [
            Eyes::Left,
            Eyes::Left,
            Eyes::Center,
            Eyes::Right,
            Eyes::Right,
            Eyes::Center,
        ][(frame / 2 % 6) as usize],
        Mood::Celebrating if frame % 10 < 5 => Eyes::Closed,
        Mood::Thinking if frame % 16 < 8 => Eyes::Right,
        Mood::Idle => Eyes::Center,
        _ if frame.is_multiple_of(34) => Eyes::Closed,
        _ => Eyes::Center,
    }
}

fn bob(mood: Mood, frame: u64) -> f32 {
    match mood {
        Mood::Waiting | Mood::Celebrating if frame % 6 < 3 => -2.,
        Mood::Editing if !frame.is_multiple_of(2) => -1.,
        _ => 0.,
    }
}

fn jitter(mood: Mood, frame: u64) -> f32 {
    if mood == Mood::Failed && frame % 30 < 6 {
        if frame.is_multiple_of(2) { -1. } else { 1. }
    } else {
        0.
    }
}

/// The critter's pixels: `o` its body, `k` ink, `y` gold, anything else paper.
fn art(agent: Agent, eyes: Eyes) -> &'static [&'static str] {
    match agent {
        Agent::Claude => match eyes {
            Eyes::Center => &CLAUDE_CENTER,
            Eyes::Left => &CLAUDE_LEFT,
            Eyes::Right => &CLAUDE_RIGHT,
            Eyes::Closed => &CLAUDE_CLOSED,
        },
        Agent::Hermes => &HERMES,
        _ => &GENERIC,
    }
}

const CLAUDE_CENTER: [&str; 6] = [
    "..oooooooo..",
    "..okooooko..",
    "oooooooooooo",
    "oooooooooooo",
    "..oooooooo..",
    "..o.o..o.o..",
];
const CLAUDE_LEFT: [&str; 6] = [
    "..oooooooo..",
    "..kooookoo..",
    "oooooooooooo",
    "oooooooooooo",
    "..oooooooo..",
    "..o.o..o.o..",
];
const CLAUDE_RIGHT: [&str; 6] = [
    "..oooooooo..",
    "..ookooook..",
    "oooooooooooo",
    "oooooooooooo",
    "..oooooooo..",
    "..o.o..o.o..",
];
const CLAUDE_CLOSED: [&str; 6] = [
    "..oooooooo..",
    "..oooooooo..",
    "oooooooooooo",
    "oooooooooooo",
    "..oooooooo..",
    "..o.o..o.o..",
];
const HERMES: [&str; 7] = [
    "...oooo...",
    "..oyyyo...",
    "..oy.oyo..",
    "...ooo....",
    ".oooooo...",
    "o.oooo.o..",
    "..o..o....",
];
const GENERIC: [&str; 6] = [
    "..oooooo..",
    ".o......o.",
    ".o.yy.y.o.",
    ".o......o.",
    "..oooooo..",
    "..o....o..",
];

/// A 24-pixel critter for `agent` in `mood`, `elapsed` after the mood began.
pub fn avatar(agent: Agent, mood: Mood, elapsed: Duration, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let colors = &theme.colors;
    let body = match mood {
        Mood::Waiting => colors.warning,
        Mood::Failed => colors.danger,
        Mood::Celebrating => colors.success,
        Mood::Idle => colors.fg_muted,
        _ => colors.info,
    };
    let ink = colors.bg;
    let radius = theme.radius(Radius::Sm);
    let stepped = theme.reduced_motion.then_some(0);
    let frame = stepped.unwrap_or_else(|| mood.frame(elapsed)) % mood.loop_len().max(1);
    let eyes = eyes(mood, frame);
    let (dx, dy) = (jitter(mood, frame), bob(mood, frame));
    let pixels: Vec<(f32, f32, Hsla)> = art(agent, eyes)
        .iter()
        .enumerate()
        .flat_map(|(row, line)| {
            line.chars().enumerate().filter_map(move |(column, c)| {
                let color = match c {
                    'o' => body,
                    'k' => ink,
                    'y' => colors.warning,
                    _ => return None,
                };
                Some((column as f32, row as f32, color))
            })
        })
        .collect();
    let marks = decorate(mood, frame, colors);
    let paint = move |bounds: Bounds<gpui::Pixels>, (): (), window: &mut Window, _: &mut App| {
        let cell = px(2.);
        let columns = pixels.iter().map(|(x, ..)| *x).fold(0., f32::max) + 1.;
        let rows = pixels.iter().map(|(_, y, _)| *y).fold(0., f32::max) + 1.;
        let left = bounds.origin.x + (bounds.size.width - px(columns) * 2.) / 2. + px(dx);
        let top = bounds.origin.y + (bounds.size.height - px(rows) * 2.) / 2. + px(dy);
        for (x, y, color) in &pixels {
            let at = point(left + px(*x) * 2., top + px(*y) * 2.);
            window.paint_quad(gpui::fill(Bounds::new(at, size(cell, cell)), *color));
        }
        let center = point(
            bounds.origin.x + bounds.size.width / 2.,
            bounds.origin.y + bounds.size.height / 2.,
        );
        for (x, y, side, color) in marks {
            let at = point(center.x + px(x), center.y + px(y));
            window.paint_quad(gpui::fill(Bounds::new(at, size(px(side), px(side))), color));
        }
    };
    div()
        .size(px(24.))
        .flex_none()
        .rounded(radius)
        .border_1()
        .border_color(colors.border)
        .bg(colors.bg)
        .child(canvas(|_, _, _| (), paint).size_full())
        .into_any_element()
}

/// The mood's marks beside the critter: `(x, y, side, color)` from its centre.
fn decorate(
    mood: Mood,
    frame: u64,
    colors: &ely_gpui_component::theme::Palette,
) -> Vec<(f32, f32, f32, Hsla)> {
    let mut marks = Vec::new();
    match mood {
        Mood::Thinking => {
            for i in 0..3 {
                let on = (frame / 3) % 4 > i as u64;
                marks.push((
                    4. + i as f32 * 3.,
                    -8. - i as f32 * 3.,
                    2.5,
                    colors.fg.opacity(if on { 0.95 } else { 0.2 }),
                ));
            }
        }
        Mood::Reading => {
            let y = -6. + (frame % 8) as f32 * 1.8;
            marks.push((-9., y, 1.5, colors.accent));
        }
        Mood::Editing => {
            for i in 0..4 {
                if (frame + i * 3) % 5 < 2 {
                    marks.push((-8. + i as f32 * 3., 8., 2., colors.warning));
                }
            }
        }
        Mood::Running => {
            let on = if frame % 6 < 3 { 1. } else { 0.3 };
            marks.push((8., -2., 2., colors.accent.opacity(on)));
            marks.push((10., 0., 1.5, colors.accent.opacity(on)));
        }
        Mood::Waiting => {
            if frame % 4 < 2 {
                marks.push((0., -10., 2., colors.warning));
                marks.push((2., -8., 2., colors.warning));
            }
        }
        Mood::Celebrating => {
            let spots = [
                (-8., -8.),
                (7., -9.),
                (-9., 4.),
                (8., 5.),
                (0., -10.),
                (-5., 8.),
                (6., 8.),
            ];
            for (i, (x, y)) in spots.iter().enumerate() {
                if (frame + i as u64 * 2) % 7 < 3 {
                    marks.push((*x, *y, 2., colors.success));
                }
            }
        }
        Mood::Failed => {
            let color = colors.danger.opacity(if frame % 8 < 4 { 1. } else { 0.4 });
            for d in -2..=2 {
                let d = d as f32;
                marks.push((7. + d, -8. + d, 1.5, color));
                marks.push((7. + d, -8. - d, 1.5, color));
            }
        }
        Mood::Idle => {}
    }
    marks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::term::{Kind, State};

    fn record(msg: &str) -> Record {
        Record {
            state: State::Working,
            kind: None::<Kind>,
            progress: None,
            app: None,
            title: None,
            msg: Some(msg.into()),
        }
    }

    #[test]
    fn a_working_session_names_its_tool_as_a_mood() {
        let now = Duration::from_secs(1);
        let of = |msg: &str| Mood::of(Look::Working(None), now, Some(&record(msg)));
        assert_eq!(of("Read: a.rs"), Mood::Reading);
        assert_eq!(of("Edit: a.rs"), Mood::Editing);
        assert_eq!(of("Bash: cargo test"), Mood::Running);
        assert_eq!(of("TodoWrite: x"), Mood::Thinking);
        assert_eq!(Mood::of(Look::Working(None), now, None), Mood::Thinking);
    }

    #[test]
    fn a_finished_session_celebrates_six_seconds() {
        let done = Look::Done;
        assert_eq!(
            Mood::of(done, Duration::from_secs(1), None),
            Mood::Celebrating
        );
        assert_eq!(Mood::of(done, CELEBRATE, None), Mood::Idle);
        assert!(Mood::Celebrating.moves());
        assert!(!Mood::Idle.moves());
    }

    #[test]
    fn idle_eyes_stay_open_and_a_blink_closes_them() {
        assert_eq!(eyes(Mood::Idle, 0), Eyes::Center);
        assert_eq!(eyes(Mood::Thinking, 0), Eyes::Right);
        assert_eq!(eyes(Mood::Thinking, 24), Eyes::Center);
        assert_eq!(eyes(Mood::Failed, 34), Eyes::Closed);
        assert_eq!(bob(Mood::Waiting, 0), -2.);
        assert_eq!(bob(Mood::Idle, 0), 0.);
        assert_eq!(jitter(Mood::Failed, 0), -1.);
        assert_eq!(jitter(Mood::Failed, 10), 0.);
    }
}
