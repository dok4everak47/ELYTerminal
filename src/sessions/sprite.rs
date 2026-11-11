//! The agent in a session's row: a pixel critter whose mood is what its session is doing.

use std::time::{Duration, Instant};

use ely_gpui_component::theme::ActiveTheme;
use gpui::{
    AnyElement, App, Bounds, Hsla, IntoElement, ParentElement, Styled, Window, canvas, div, px,
};

mod art;
mod clip;
mod marks;
mod tools;
mod whale;

use super::orb::Look;
use crate::term::{Agent, Record};
use art::Eyes;

/// One step of the critter's film, as GhosttyEXTREME steps it, and how long a finish celebrates.
pub const FRAME: Duration = Duration::from_millis(160);
pub const CELEBRATE: Duration = Duration::from_secs(6);

/// The frames of an idle Claude's blink.
const IDLE: u64 = 34;

/// The box a mark takes; GhosttyEXTREME's decorations are drawn in its 34-point canvas and clipped here.
const BOX: f32 = 24.;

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

    fn frame(self, elapsed: Duration) -> u64 {
        (elapsed.as_millis() / FRAME.as_millis()) as u64
    }

    fn loop_len(self) -> u64 {
        match self {
            Mood::Thinking => 48,
            Mood::Reading => 24,
            Mood::Editing => 10,
            Mood::Running => 6,
            Mood::Waiting => 12,
            Mood::Celebrating => 40,
            Mood::Failed => 120,
            Mood::Idle => IDLE,
        }
    }
}

/// The step a row's mark needs at `elapsed`: a moving mood at each frame, an idle Claude at its blink's two, DeepSeek's whale at every step.
pub fn step(agent: Agent, mood: Mood, elapsed: Duration) -> Option<Duration> {
    if agent == Agent::DeepSeek {
        return Some(whale::STEP);
    }
    if mood != Mood::Idle {
        return Some(FRAME);
    }
    if agent != Agent::Claude {
        return None;
    }
    let frame = mood.frame(elapsed);
    if frame.is_multiple_of(IDLE) {
        return Some(FRAME);
    }
    let next = Duration::from_millis((frame / IDLE + 1) * IDLE * FRAME.as_millis() as u64);
    Some(next.saturating_sub(elapsed))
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

/// The clock a critter shows `mood` from: a change of agent or mood starts it again, as the source keys its film.
pub fn clock(
    held: Option<(Agent, Mood, Instant)>,
    agent: Agent,
    mood: Mood,
    now: Instant,
) -> (Agent, Mood, Instant) {
    match held {
        Some((shown, was, since)) if shown == agent && was == mood => (agent, mood, since),
        _ => (agent, mood, now),
    }
}

/// The eyes `agent` shows in `mood` at `frame`, as GhosttyEXTREME moves them.
fn eyes(agent: Agent, mood: Mood, frame: u64) -> Eyes {
    match mood {
        Mood::Reading => match (frame / 2) % 6 {
            0 | 1 => Eyes::Left,
            3 | 4 => Eyes::Right,
            _ => Eyes::Center,
        },
        Mood::Celebrating if frame % 10 < 5 => Eyes::Closed,
        Mood::Thinking if frame % 16 < 8 => Eyes::Right,
        // An idle critter that never blinks holds its eyes; a Claude blinks on the loop's first frame.
        Mood::Idle if agent != Agent::Claude => Eyes::Center,
        _ if frame.is_multiple_of(IDLE) => Eyes::Closed,
        _ => Eyes::Center,
    }
}

/// How far the critter hops, in points, as GhosttyEXTREME bobs it.
fn hop(mood: Mood, frame: u64) -> f32 {
    match mood {
        Mood::Waiting if frame % 6 < 3 => -2.,
        Mood::Celebrating if frame % 4 < 2 => -2.,
        Mood::Editing if !frame.is_multiple_of(2) => -1.,
        _ => 0.,
    }
}

/// How far an error shakes it, in points.
fn shake(mood: Mood, frame: u64) -> f32 {
    if mood == Mood::Failed && frame % 30 < 6 {
        if frame.is_multiple_of(2) { -1. } else { 1. }
    } else {
        0.
    }
}

/// The step a row with no agent takes: its default whale moves in every mood.
pub fn default_step() -> Duration {
    whale::STEP
}

/// The figure a row shows while it runs no agent: the whale maid at rest.
pub fn default_avatar(elapsed: Duration, cx: &App) -> AnyElement {
    let still = cx.theme().reduced_motion || cx.reduce_motion();
    whale::avatar(Mood::Idle, elapsed, still, cx)
}

/// A 24-pixel critter for `agent` in `mood`, `elapsed` after the mood began; DeepSeek's whale maid in its place.
pub fn avatar(agent: Agent, mood: Mood, elapsed: Duration, cx: &App) -> AnyElement {
    let still = cx.theme().reduced_motion || cx.reduce_motion();
    if agent == Agent::DeepSeek {
        return whale::avatar(mood, elapsed, still, cx);
    }
    let frame = if still {
        0
    } else {
        mood.frame(elapsed) % mood.loop_len().max(1)
    };
    let eyes = if still {
        Eyes::Center
    } else {
        eyes(agent, mood, frame)
    };
    let (dx, dy) = if still {
        (0., 0.)
    } else {
        (shake(mood, frame), hop(mood, frame))
    };
    let lines = art::art(agent, eyes);
    let pixel = art::cell(agent);
    let columns = lines.iter().map(|line| line.len()).max().unwrap_or(0) as f32;
    let rows = lines.len() as f32;
    let pixels: Vec<(f32, f32, Hsla)> = lines
        .iter()
        .enumerate()
        .flat_map(|(row, line)| {
            line.chars().enumerate().filter_map(move |(column, c)| {
                art::tint(agent, c).map(|color| (column as f32, row as f32, color))
            })
        })
        .collect();
    let marks = if still {
        Vec::new()
    } else {
        marks::marks(mood, frame)
    };
    let paint = move |bounds: Bounds<gpui::Pixels>, (): (), window: &mut Window, _: &mut App| {
        let center = (
            f32::from(bounds.origin.x) + f32::from(bounds.size.width) / 2.,
            f32::from(bounds.origin.y) + f32::from(bounds.size.height) / 2.,
        );
        clip::ground(center, window);
        let left = center.0 - columns * pixel / 2. + dx;
        let top = center.1 - rows * pixel / 2. + dy;
        for (x, y, color) in &pixels {
            let at = (left + x * pixel - center.0, top + y * pixel - center.1);
            clip::paint(at, (pixel, pixel), *color, center, window);
        }
        marks::draw(&marks, center, window);
        clip::hairline(center, window);
    };
    div()
        .size(px(BOX))
        .flex_none()
        .overflow_hidden()
        .child(canvas(|_, _, _| (), paint).size_full())
        .into_any_element()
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
    fn a_finished_session_celebrates_six_seconds() {
        let done = Look::Done;
        assert_eq!(CELEBRATE, Duration::from_secs(6));
        assert_eq!(
            Mood::of(done, Duration::from_secs(1), None),
            Mood::Celebrating
        );
        assert_eq!(Mood::of(done, CELEBRATE, None), Mood::Idle);
        assert_eq!(
            step(Agent::Claude, Mood::Celebrating, Duration::ZERO),
            Some(FRAME)
        );
    }

    #[test]
    fn the_critter_is_ghosttyextreme_s() {
        assert_eq!(FRAME, Duration::from_millis(160));
        let loops = [
            (Mood::Reading, 24),
            (Mood::Thinking, 48),
            (Mood::Editing, 10),
            (Mood::Running, 6),
            (Mood::Waiting, 12),
            (Mood::Celebrating, 40),
            (Mood::Failed, 120),
            (Mood::Idle, 34),
        ];
        for (mood, frames) in loops {
            assert_eq!(mood.loop_len(), frames, "{mood:?}");
        }
        let claude = art::art(Agent::Claude, Eyes::Center);
        assert_eq!(claude.len(), 6);
        assert!(claude.iter().all(|line| line.len() == 12));
        assert_eq!(claude[1], "..okooooko..");
        assert_eq!(art::art(Agent::Claude, Eyes::Left)[1], "..kooookoo..");
        assert_eq!(art::art(Agent::Claude, Eyes::Right)[1], "..ookooook..");
        assert_eq!(art::art(Agent::Claude, Eyes::Closed)[1], "..oooooooo..");
        let hermes = art::art(Agent::Hermes, Eyes::Center);
        assert_eq!(hermes.len(), 7);
        assert!(hermes.iter().all(|line| line.len() == 10));
        let construct = art::art(Agent::Codex, Eyes::Center);
        assert_eq!(construct.len(), 6);
        assert!(construct.iter().all(|line| line.len() == 10));
        assert_eq!(eyes(Agent::Claude, Mood::Reading, 0), Eyes::Left);
        assert_eq!(eyes(Agent::Claude, Mood::Thinking, 0), Eyes::Right);
        assert_eq!(eyes(Agent::Claude, Mood::Celebrating, 0), Eyes::Closed);
        assert_eq!(eyes(Agent::Claude, Mood::Idle, 34), Eyes::Closed);
        assert_eq!(eyes(Agent::Hermes, Mood::Idle, 0), Eyes::Center);
        assert_eq!(hop(Mood::Waiting, 0), -2.);
        assert_eq!(hop(Mood::Editing, 1), -1.);
        assert_eq!(shake(Mood::Failed, 0), -1.);
        let running = marks::marks(Mood::Running, 0);
        assert_eq!(running.len(), 4);
        assert!(
            running.iter().all(|mark| mark.w == 2. && mark.h == 2.),
            "the source's prompt uses its 2-point default"
        );
    }

    #[test]
    fn a_new_mood_or_agent_starts_the_film_again() {
        let start = Instant::now();
        let later = start + Duration::from_secs(5);
        let shown = Some((Agent::Claude, Mood::Reading, start));
        assert_eq!(
            clock(shown, Agent::Claude, Mood::Reading, later),
            (Agent::Claude, Mood::Reading, start),
            "a progress change keeps the film"
        );
        assert_eq!(
            clock(shown, Agent::Claude, Mood::Running, later),
            (Agent::Claude, Mood::Running, later),
            "a new tool starts it over"
        );
        assert_eq!(
            clock(shown, Agent::Hermes, Mood::Reading, later),
            (Agent::Hermes, Mood::Reading, later)
        );
    }

    #[test]
    fn an_idle_claude_blinks_and_another_agent_rests() {
        assert_eq!(step(Agent::Claude, Mood::Idle, Duration::ZERO), Some(FRAME));
        let until = step(Agent::Claude, Mood::Idle, FRAME).expect("a wake");
        assert_eq!(until, Duration::from_millis(34 * 160) - FRAME);
        assert_eq!(
            step(Agent::Claude, Mood::Idle, Duration::from_millis(34 * 160)),
            Some(FRAME)
        );
        assert_eq!(step(Agent::Hermes, Mood::Idle, Duration::ZERO), None);
        assert_eq!(
            step(Agent::Claude, Mood::Waiting, Duration::ZERO),
            Some(FRAME)
        );
    }

    #[test]
    fn a_pixel_is_two_points_and_the_other_sprites_eight_tenths_of_one() {
        assert_eq!(art::cell(Agent::Claude), 2.);
        assert_eq!(art::cell(Agent::Hermes), 1.6);
        assert_eq!(art::cell(Agent::Codex), 1.6);
        // Claude's 12 by 6 face fills 24 by 12 of the box; the construct's 10 by 6 fills 16 by 9.6.
        let claude = art::art(Agent::Claude, Eyes::Center);
        let width = claude[0].len() as f32 * art::cell(Agent::Claude);
        assert_eq!(width, BOX, "the face spans the box");
        let construct = art::art(Agent::Codex, Eyes::Center);
        let width = construct[0].len() as f32 * art::cell(Agent::Codex);
        assert!((width - 16.).abs() < 0.01, "{width}");
    }

    #[test]
    fn deepseek_draws_the_construct_in_its_own_blue() {
        assert_eq!(
            art::art(Agent::DeepSeek, Eyes::Center),
            art::art(Agent::Codex, Eyes::Center),
            "every agent but Claude and Hermes draws the construct"
        );
        assert_eq!(art::tint(Agent::DeepSeek, 'o'), Some(art::hue(0x4D6BFE)));
        assert_eq!(art::tint(Agent::DeepSeek, 'c'), Some(art::core()));
        assert_eq!(art::cell(Agent::DeepSeek), 1.6);
    }
}
