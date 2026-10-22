//! GhosttyEXTREME's agent sprites, used by the owner's leave: its `AgentSprite` and `MoodSprite`.

use gpui::{Hsla, rgb};

use crate::term::Agent;

/// Claude Code's orange, the body of its critter.
const CLAUDE: u32 = 0xD97757;
/// The ink its eyes cut into that body, and the ground behind every sprite.
const INK: u32 = 0x0B0A09;
/// The hairline around that ground.
const LINE: u32 = 0x2E271D;
/// Hermes' violet, and the gold of its eyes.
const HERMES: u32 = 0x9B7BEA;
const GOLD: u32 = 0xDEB86E;
/// The eye of every other agent's construct.
const CORE: u32 = 0x78DCEB;
/// DeepSeek's blue, from its own mark.
const DEEPSEEK: u32 = 0x4D6BFE;
/// The gray an agent no brand names wears.
const UNKNOWN: u32 = 0x737373;
/// The marks' colors: a thought, a warning, a failure.
const TEXT: u32 = 0xD8CFBF;
const WARN: u32 = 0xD9A55B;
const DANGER: u32 = 0xD0695E;

/// Where a sprite's eyes look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Eyes {
    Center,
    Left,
    Right,
    Closed,
}

pub(super) fn hue(hex: u32) -> Hsla {
    Hsla::from(rgb(hex))
}

pub(super) fn ink() -> Hsla {
    hue(INK)
}

pub(super) fn line() -> Hsla {
    hue(LINE)
}

pub(super) fn text() -> Hsla {
    hue(TEXT)
}

pub(super) fn gold() -> Hsla {
    hue(GOLD)
}

pub(super) fn core() -> Hsla {
    hue(CORE)
}

pub(super) fn warn() -> Hsla {
    hue(WARN)
}

pub(super) fn danger() -> Hsla {
    hue(DANGER)
}

/// The bitmap `agent` shows with `eyes`, one character a pixel.
pub(super) fn art(agent: Agent, eyes: Eyes) -> &'static [&'static str] {
    match agent {
        Agent::Claude => match eyes {
            Eyes::Center => &CLAUDE_CENTER,
            Eyes::Left => &CLAUDE_LEFT,
            Eyes::Right => &CLAUDE_RIGHT,
            Eyes::Closed => &CLAUDE_CLOSED,
        },
        Agent::Hermes => &HERMES_ART,
        _ => &CONSTRUCT,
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
const HERMES_ART: [&str; 7] = [
    "...ggg....",
    "..gyyyg...",
    "..gy.yg...",
    "...ggg....",
    ".gggggg...",
    "g.gggg.g..",
    "..g..g....",
];
const CONSTRUCT: [&str; 6] = [
    "..oooooo..",
    ".o......o.",
    ".o.cc.c.o.",
    ".o......o.",
    "..oooooo..",
    "..o....o..",
];

/// The color a pixel takes: the body its agent's brand, an eye its own.
pub(super) fn tint(agent: Agent, pixel: char) -> Option<Hsla> {
    let hex = match pixel {
        'o' | 'g' => brand(agent),
        'k' => INK,
        'y' => GOLD,
        'c' => CORE,
        _ => return None,
    };
    Some(hue(hex))
}

/// The brand color a construct wears, as GhosttyEXTREME takes it from Warp's agents.
fn brand(agent: Agent) -> u32 {
    match agent {
        Agent::Claude => CLAUDE,
        Agent::Hermes => HERMES,
        // The source draws Codex's own mark in its text color, which the construct keeps here.
        Agent::Codex => TEXT,
        Agent::Gemini => 0x4285F4,
        Agent::OpenCode => 0x808080,
        Agent::Amp => 0xF34E3F,
        Agent::Copilot => 0x8534F3,
        Agent::Cursor => 0x26251E,
        Agent::Droid => 0xFFFFFF,
        Agent::Goose => 0x101010,
        Agent::DeepSeek => DEEPSEEK,
        _ => UNKNOWN,
    }
}

/// A pixel's side in points: Claude's at the source's 2, the others at its `pixel * 0.8`.
pub(super) fn cell(agent: Agent) -> f32 {
    match agent {
        Agent::Claude => 2.,
        _ => 1.6,
    }
}
