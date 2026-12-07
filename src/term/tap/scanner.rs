//! The scanner behind the tap: each OSC across reads, the full resets, and the CSI it answers.

use super::{GRAPHIC, MOST, PARAMS};
use crate::term::{notify, titles};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum State {
    #[default]
    Ground,
    Escape,
    Osc,
    Csi,
    /// `ESC _`: a kitty graphics APC, `ESC \` ends it.
    Apc,
}

/// What the scanner finds: an OSC's body with the sequence's length from OSC through ST, a full reset, the title stack's push and pop, or a kitty graphics action.
pub(crate) enum Found<'a> {
    Osc(&'a [u8], usize),
    Reset,
    Push,
    Pop,
    /// A kitty graphics action, its APC body as written with the controls the scanner skips.
    Graphics(&'a [u8]),
    /// CSI 16 t asks the cell's size in pixels; yazi waits for the answer before it draws images.
    CellSize,
    /// CSI > q asks the terminal's name and version.
    Version,
    /// CSI 19 t asks for the screen's size in characters.
    ScreenChars,
    /// CSI ? 6 n (DECXCPR) asks for the cursor and the page it stands on.
    CursorPage,
    /// CSI 8 ; rows ; cols t asks the window to take that grid.
    ResizeWindow {
        rows: u32,
        columns: u32,
    },
}

/// Finds each OSC body across reads, ended as vte ends it: at BEL, ESC, CAN or SUB, each full reset, and CSI 22 t and 23 t.
#[derive(Default)]
pub(crate) struct Osc {
    state: State,
    body: Vec<u8>,
    /// The sequence's bytes so far, the controls the body leaves out too.
    length: usize,
    overflow: bool,
    /// A CSI's first parameter while it reads as a plain number, and its fields so far.
    first: Option<u32>,
    /// The second and third parameters of a CSI that names more than one, as `CSI 8 ; rows ; cols t`.
    second: Option<u32>,
    third: Option<u32>,
    fields: usize,
    /// The CSI's private marker, `<`, `=`, `>` or `?`.
    private: Option<u8>,
    /// The CSI carried an intermediate byte, as DECSCUSR's space, so it is another sequence.
    intermediate: bool,
}

impl Osc {
    pub fn feed(&mut self, bytes: &[u8], found: &mut impl FnMut(Found)) {
        let mut rest = bytes;
        while !rest.is_empty() {
            if self.state == State::Ground {
                match rest.iter().position(|&byte| byte == 0x1b) {
                    Some(at) => {
                        self.state = State::Escape;
                        rest = &rest[at + 1..];
                    }
                    None => return,
                }
                continue;
            }
            let byte = rest[0];
            rest = &rest[1..];
            self.state = match (self.state, byte) {
                (State::Escape, b']') => {
                    self.body.clear();
                    self.length = 2;
                    self.overflow = false;
                    State::Osc
                }
                // `ESC _` opens a kitty graphics APC.
                (State::Escape, b'_') => {
                    self.body.clear();
                    self.length = 2;
                    self.overflow = false;
                    State::Apc
                }
                (State::Escape, b'c') => {
                    found(Found::Reset);
                    State::Ground
                }
                (State::Escape, b'[') => {
                    self.first = Some(0);
                    self.second = Some(0);
                    self.third = Some(0);
                    self.fields = 1;
                    self.private = None;
                    self.intermediate = false;
                    State::Csi
                }
                // vte runs controls in an escape, passes DEL and high bytes by, and stays there.
                (State::Escape, 0x00..=0x17 | 0x19 | 0x1b..=0x1f | 0x7f..=0xff) => State::Escape,
                (State::Escape, _) => State::Ground,
                (State::Osc, 0x07 | 0x18 | 0x1a) => {
                    self.finish(1, found);
                    State::Ground
                }
                // ESC ends the body, then reads as an escape: `\` makes ST, counted so.
                (State::Osc, 0x1b) => {
                    self.finish(2, found);
                    State::Escape
                }
                (State::Osc, 0x00..=0x06 | 0x08..=0x17 | 0x19 | 0x1c..=0x1f) => {
                    self.length += 1;
                    State::Osc
                }
                (State::Osc, byte) => {
                    self.length += 1;
                    if self.body.len() < self.most() {
                        self.body.push(byte);
                    } else {
                        self.overflow = true;
                    }
                    State::Osc
                }
                // A kitty graphics APC ends at BEL, CAN or SUB, like an OSC.
                (State::Apc, 0x07 | 0x18 | 0x1a) => {
                    self.finish_graphics(1, found);
                    State::Ground
                }
                // ESC ends the APC, then reads as an escape: `\` makes ST.
                (State::Apc, 0x1b) => {
                    self.finish_graphics(2, found);
                    State::Escape
                }
                (State::Apc, 0x00..=0x06 | 0x08..=0x17 | 0x19 | 0x1c..=0x1f) => {
                    self.length += 1;
                    State::Apc
                }
                (State::Apc, byte) => {
                    self.length += 1;
                    if self.body.len() < GRAPHIC {
                        self.body.push(byte);
                    } else {
                        self.overflow = true;
                    }
                    State::Apc
                }
                // In a CSI, as in vte: CAN and SUB cancel, ESC restarts, controls run, DEL and high bytes pass by.
                (State::Csi, 0x18 | 0x1a) => State::Ground,
                (State::Csi, 0x1b) => State::Escape,
                (State::Csi, 0x00..=0x1f | 0x7f..=0xff) => State::Csi,
                (State::Csi, b'0'..=b'9') => {
                    let digit = u32::from(byte - b'0');
                    let add = |at: &mut Option<u32>| {
                        *at = at.map(|one| one.saturating_mul(10).saturating_add(digit));
                    };
                    match self.fields {
                        1 => add(&mut self.first),
                        2 => add(&mut self.second),
                        3 => add(&mut self.third),
                        _ => {}
                    }
                    State::Csi
                }
                (State::Csi, b';' | b':') => {
                    self.fields += 1;
                    State::Csi
                }
                (State::Csi, b't') => {
                    match self.first.filter(|_| self.fields <= PARAMS) {
                        Some(22) if self.private.is_none() => found(Found::Push),
                        Some(23) if self.private.is_none() => found(Found::Pop),
                        // 16 t asks the cell's size in pixels, 19 t the screen's size in characters.
                        Some(16) if self.private.is_none() && !self.intermediate => {
                            found(Found::CellSize)
                        }
                        Some(19) if self.private.is_none() && !self.intermediate => {
                            found(Found::ScreenChars)
                        }
                        // 8 t asks the window to take a grid of rows by columns; a program may not always.
                        Some(8) if self.private.is_none() && !self.intermediate => {
                            match (self.second, self.third) {
                                (Some(rows), Some(columns)) if rows > 0 && columns > 0 => {
                                    found(Found::ResizeWindow { rows, columns })
                                }
                                (Some(rows), Some(columns)) => log::debug!(
                                    "tap: CSI 8 t asks for {columns} by {rows} cells; a zero leaves the window alone"
                                ),
                                _ => log::debug!("tap: CSI 8 t names no grid"),
                            }
                        }
                        _ => {}
                    }
                    State::Ground
                }
                // `CSI ? 6 n` asks for the cursor page and where on it the cursor stands.
                (State::Csi, b'n') => {
                    if self.private == Some(b'?') && self.first == Some(6) && self.fields == 1 {
                        found(Found::CursorPage);
                    }
                    State::Ground
                }
                // `CSI > q` asks the terminal's name and version; DECSCUSR's `CSI 6 SP q` is not it.
                (State::Csi, b'q') if self.private == Some(b'>') => {
                    found(Found::Version);
                    State::Ground
                }
                (State::Csi, 0x40..=0x7e) => State::Ground,
                // A private marker or an intermediate makes another sequence; its number counts too.
                (State::Csi, b'<' | b'=' | b'>' | b'?') => {
                    self.first = Some(0);
                    self.private = Some(byte);
                    State::Csi
                }
                (State::Csi, 0x20..=0x2f) => {
                    self.first = None;
                    self.intermediate = true;
                    State::Csi
                }
                (State::Ground, _) => unreachable!("ground scans by position"),
            };
        }
    }

    /// The longest body kept: an OSC 99's holds its payload past its metadata, a title's more.
    fn most(&self) -> usize {
        if self.body.starts_with(b"99;") {
            notify::BODY
        } else if self.body.starts_with(b"0;") || self.body.starts_with(b"2;") {
            titles::LONGEST
        } else {
            MOST
        }
    }

    fn finish(&mut self, end: usize, found: &mut impl FnMut(Found)) {
        if self.overflow {
            log::warn!("pty: an OSC over {} bytes dropped", self.most());
        } else {
            found(Found::Osc(&self.body, self.length + end));
        }
        self.body.clear();
    }

    /// Ends a kitty graphics APC, dropping one over `GRAPHIC` bytes whole and logging it.
    fn finish_graphics(&mut self, _end: usize, found: &mut impl FnMut(Found)) {
        if self.overflow {
            log::warn!("pty: a kitty graphics APC over {} bytes dropped", GRAPHIC);
        } else {
            found(Found::Graphics(&self.body));
        }
        self.body.clear();
    }
}
