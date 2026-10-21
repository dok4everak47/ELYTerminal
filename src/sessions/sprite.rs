//! The agent in a session's row: a pixel critter whose mood is what its session is doing.

use std::time::Duration;

use ely_gpui_component::theme::{ActiveTheme, Radius};
use gpui::{
    AnyElement, App, Bounds, Hsla, IntoElement, ParentElement, Styled, Window, canvas, div, point,
    px, size,
};

mod tools;

use super::orb::Look;
use crate::term::{Agent, Record};

/// One step of the critter's film, and how long a finished one celebrates.
pub const FRAME: Duration = Duration::from_millis(200);
pub const CELEBRATE: Duration = Duration::from_secs(5);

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
            Look::Working(_) => tools::mood(tools::tool(record)),
        }
    }

    /// Whether a shown critter redraws at each step; a settled one holds still.
    pub fn moves(self) -> bool {
        self != Mood::Idle
    }

    fn frame(self, elapsed: Duration) -> u64 {
        (elapsed.as_millis() / FRAME.as_millis()) as u64
    }

    fn loop_len(self) -> u64 {
        match self {
            Mood::Thinking => 36,
            Mood::Reading => 20,
            Mood::Editing => 10,
            Mood::Running => 7,
            Mood::Waiting => 14,
            Mood::Celebrating => 26,
            Mood::Failed => 48,
            Mood::Idle => 1,
        }
    }
}

/// Under reduced motion, when a still frame would change, so the window wakes once then.
pub fn wake(look: Look, elapsed: Duration, sigil: bool) -> Option<Duration> {
    if !matches!(look, Look::Done) {
        return None;
    }
    let left = CELEBRATE.saturating_sub(elapsed);
    let mut wait = (!left.is_zero()).then_some(left);
    let flare = crate::workspace::sigil::FLARE.saturating_sub(elapsed);
    if sigil && !flare.is_zero() {
        wait = Some(wait.map_or(flare, |wait| wait.min(flare)));
    }
    wait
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
        Mood::Reading => match (frame / 3) % 4 {
            0 => Eyes::Left,
            2 => Eyes::Right,
            _ => Eyes::Center,
        },
        Mood::Celebrating if frame % 6 < 3 => Eyes::Closed,
        Mood::Thinking if frame.is_multiple_of(10) => Eyes::Right,
        Mood::Idle => Eyes::Center,
        _ => Eyes::Center,
    }
}

fn hop(mood: Mood, frame: u64) -> f32 {
    match mood {
        Mood::Waiting if frame % 8 < 4 => -1.,
        Mood::Celebrating if frame.is_multiple_of(2) => -2.,
        _ => 0.,
    }
}

fn shake(mood: Mood, frame: u64) -> f32 {
    if mood == Mood::Failed && frame % 20 < 5 {
        if frame.is_multiple_of(2) { -1. } else { 1. }
    } else {
        0.
    }
}

/// The critter's pixels: `o` body, `k` ink.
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

const CLAUDE_CENTER: [&str; 8] = [
    "....o....",
    "...ooo...",
    "..ooooo..",
    ".ooooooo.",
    ".okooook.",
    ".ooooooo.",
    "..ooooo..",
    "..o.o.o..",
];
const CLAUDE_LEFT: [&str; 8] = [
    "....o....",
    "...ooo...",
    "..ooooo..",
    ".ooooooo.",
    ".kooooko.",
    ".ooooooo.",
    "..ooooo..",
    "..o.o.o..",
];
const CLAUDE_RIGHT: [&str; 8] = [
    "....o....",
    "...ooo...",
    "..ooooo..",
    ".ooooooo.",
    ".ookoook.",
    ".ooooooo.",
    "..ooooo..",
    "..o.o.o..",
];
const CLAUDE_CLOSED: [&str; 8] = [
    "....o....",
    "...ooo...",
    "..ooooo..",
    ".ooooooo.",
    ".ooooooo.",
    ".ooooooo.",
    "..ooooo..",
    "..o.o.o..",
];
const HERMES: [&str; 8] = [
    "o.......o",
    "oo.....oo",
    ".oo.o.oo.",
    "..ooooo..",
    ".ooyyooo.",
    "..ooooo..",
    ".oo...oo.",
    "o.......o",
];
const GENERIC: [&str; 8] = [
    ".ooooooo.",
    "ooooooooo",
    "ooookoooo",
    "ooookoooo",
    "ooooooooo",
    ".ooooooo.",
    "..o...o..",
    ".........",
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
    let still = theme.reduced_motion || cx.reduce_motion();
    let frame = if still {
        0
    } else {
        mood.frame(elapsed) % mood.loop_len().max(1)
    };
    let eyes = eyes(mood, frame);
    let (dx, dy) = (shake(mood, frame), hop(mood, frame));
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

/// The mood's marks beside the critter: `(x, y, side, color)` from its centre, inside the box.
fn decorate(
    mood: Mood,
    frame: u64,
    colors: &ely_gpui_component::theme::Palette,
) -> Vec<(f32, f32, f32, Hsla)> {
    let mut marks = Vec::new();
    match mood {
        Mood::Thinking => {
            for i in 0..3 {
                let lit = (frame / 4) % 4 > i as u64;
                marks.push((
                    -5. + i as f32 * 5.,
                    -8.,
                    2.,
                    colors.fg.opacity(if lit { 0.9 } else { 0.25 }),
                ));
            }
        }
        Mood::Reading => {
            if frame % 4 < 2 {
                marks.push((-8., 6., 2., colors.accent));
                marks.push((-8., 8., 2., colors.accent));
            } else {
                marks.push((-6., 6., 2., colors.accent));
                marks.push((-6., 8., 2., colors.accent));
            }
        }
        Mood::Editing => {
            let dy = if frame.is_multiple_of(2) { 0. } else { 1. };
            marks.push((7., -1. + dy, 2., colors.warning));
            marks.push((7., 1. + dy, 2., colors.warning));
            marks.push((7., 3. + dy, 2., colors.warning));
        }
        Mood::Running => {
            let on = frame % 4 < 2;
            let color = colors.accent.opacity(if on { 1. } else { 0.35 });
            marks.push((7., -2., 2., color));
            marks.push((7., 0., 2., color));
        }
        Mood::Waiting => {
            if frame % 4 < 2 {
                marks.push((6., -8., 2., colors.warning));
                marks.push((6., -6., 2., colors.warning));
                marks.push((6., -3., 2., colors.warning));
            }
        }
        Mood::Celebrating => {
            let corners = [(-8., -8.), (6., -8.), (-8., 6.), (6., 6.)];
            for (i, (x, y)) in corners.iter().enumerate() {
                if (frame / 2 + i as u64) % 3 < 2 {
                    marks.push((*x, *y, 2., colors.success));
                    marks.push((*x + 2., *y, 1.5, colors.warning));
                }
            }
        }
        Mood::Failed => {
            // A crack stepping down the corner, lit on its own three-beat.
            let color = colors.danger.opacity(if (frame / 3).is_multiple_of(3) {
                0.3
            } else {
                0.9
            });
            marks.push((6., -8., 1.5, color));
            marks.push((4., -6., 1.5, color));
            marks.push((6., -4., 1.5, color));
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
            pgrp: None,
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
        assert_eq!(of("read_file: /x"), Mood::Reading);
        assert_eq!(of("write_file: /x"), Mood::Editing);
        assert_eq!(of("terminal: ls"), Mood::Running);
        assert_eq!(of("execute_code: x"), Mood::Running);
        assert_eq!(of("web_extract: https://x"), Mood::Reading);
        assert_eq!(of("read_terminal: 1"), Mood::Reading);
        assert_eq!(of("session_search: x"), Mood::Reading);
        assert_eq!(of("skill_manage: x"), Mood::Editing);
        assert_eq!(of("browser_exec: x"), Mood::Running);
        assert_eq!(of("browser_click: x"), Mood::Running);
        assert_eq!(of("browser_snapshot: x"), Mood::Reading);
        assert_eq!(of("computer_use: x"), Mood::Running);
        assert_eq!(of("process_manage: x"), Mood::Running);
        assert_eq!(of("text_to_speech: x"), Mood::Running);
        assert_eq!(of("close_terminal: x"), Mood::Running);
        assert_eq!(of("kanban_list: x"), Mood::Reading);
        assert_eq!(of("kanban_create: x"), Mood::Editing);
        assert_eq!(of("browser_dialog: accept"), Mood::Running);
        assert_eq!(of("video_analyze: x"), Mood::Reading);
        assert_eq!(of("video_generate: x"), Mood::Running);
        assert_eq!(of("set_theme: dark"), Mood::Running);
        assert_eq!(of("show_tip: x"), Mood::Running);
        assert_eq!(of("annotate_preview: x"), Mood::Running);
        assert_eq!(of("x_search: x"), Mood::Reading);
        assert_eq!(of("feishu_doc_read: x"), Mood::Reading);
        assert_eq!(of("feishu_drive_list_comments: x"), Mood::Reading);
        assert_eq!(of("feishu_drive_reply_comment: x"), Mood::Running);
        assert_eq!(of("todo_list: x"), Mood::Editing);
        assert_eq!(of("memory: add"), Mood::Editing);
        assert_eq!(of("drive_preview: elements"), Mood::Running);
        assert_eq!(of("focus_pane: chat"), Mood::Running);
        assert_eq!(of("gui_tour: start"), Mood::Running);
        assert_eq!(of("react_to_message: x"), Mood::Running);
        assert_eq!(of("manage_catalog: x"), Mood::Running);
        assert_eq!(of("manage_connections: x"), Mood::Running);
        assert_eq!(of("setup_beat: x"), Mood::Running);
        assert_eq!(of("desktop_preview: open"), Mood::Running);
        assert_eq!(of("browser_navigate: x"), Mood::Running);
        assert_eq!(of("browser_back: x"), Mood::Running);
        assert_eq!(of("yb_query_group_members: x"), Mood::Reading);
        assert_eq!(of("yb_send_dm: x"), Mood::Running);
        assert_eq!(of("clarify: x"), Mood::Thinking);
        assert_eq!(of("a2a_discover: x"), Mood::Reading);
        assert_eq!(of("a2a_history: x"), Mood::Reading);
        assert_eq!(of("a2a_list: x"), Mood::Reading);
        assert_eq!(of("a2a_call: x"), Mood::Running);
        assert_eq!(of("a2a_orchestrate: x"), Mood::Running);
        assert_eq!(of("discord: x"), Mood::Running);
        assert_eq!(of("discord_admin: x"), Mood::Running);
        assert_eq!(of("xai_video_edit: x"), Mood::Running);
        assert_eq!(of("xai_video_extend: x"), Mood::Running);
        assert_eq!(Mood::of(Look::Working(None), now, None), Mood::Thinking);
        assert_eq!(of("Read failed"), Mood::Reading);
        assert_eq!(of("Bash failed"), Mood::Running);
    }

    #[test]
    fn a_wake_counts_the_gild_only_while_the_sigil_shows() {
        assert_eq!(wake(Look::Done, Duration::ZERO, false), Some(CELEBRATE));
        assert_eq!(
            wake(Look::Done, Duration::ZERO, true),
            Some(crate::workspace::sigil::FLARE)
        );
        assert_eq!(wake(Look::Working(None), Duration::ZERO, true), None);
    }

    #[test]
    fn a_finished_session_celebrates_five_seconds() {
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
    fn every_mood_speaks_inside_the_box() {
        let colors = ely_gpui_component::theme::Palette::dark(false);
        for mood in [
            Mood::Idle,
            Mood::Thinking,
            Mood::Reading,
            Mood::Editing,
            Mood::Running,
            Mood::Waiting,
            Mood::Celebrating,
            Mood::Failed,
        ] {
            for frame in 0..mood.loop_len() {
                for (x, y, side, _) in decorate(mood, frame, &colors) {
                    assert!(
                        x + 12. >= 0. && x + 12. + side <= 24.,
                        "{mood:?} frame {frame}: x {x} leaves the box"
                    );
                    assert!(
                        y + 12. >= 0. && y + 12. + side <= 24.,
                        "{mood:?} frame {frame}: y {y} leaves the box"
                    );
                }
            }
        }
    }
}
