//! The private modes the tap follows before the parser.

use futures::channel::mpsc::UnboundedSender;

use super::PARAMS;
use crate::term::{mouse::MouseMode, pty::PtyEvent};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Csi {
    #[default]
    Ground,
    Escape,
    Bracket,
    Private,
}

/// The private modes a program sets: which mouse it reports, whether Backspace sends BS, and whether it wants to hear when the view hides.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Flags {
    pub mouse: MouseMode,
    /// Mode 67, DECBKM: Backspace sends `0x08` rather than `0x7f`.
    pub backarrow: bool,
    /// Mode 2033: the program asks to hear when the terminal is visible.
    pub visibility: bool,
}

impl Flags {
    /// Follows `CSI ? mode h` or `l`; as xterm holds them, a reset ends each.
    fn apply(&mut self, mode: u32, set: bool) {
        match mode {
            67 => self.backarrow = set,
            2033 => self.visibility = set,
            mode => self.mouse.apply(mode, set),
        }
    }
}

/// What one read of the tap's bytes changed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct News {
    /// The modes, when a sequence changed one.
    pub modes: Option<Flags>,
    /// `CSI ? 998 n`: a program asks whether the view stands visible now.
    pub asked: bool,
}

impl News {
    /// Tells the view what a read changed: the modes, and the query that asks for a report now.
    pub(super) fn send(self, events: &UnboundedSender<PtyEvent>, pid: u32) {
        if let Some(flags) = self.modes {
            log::info!("pty {pid}: modes {flags:?}");
            if events.unbounded_send(PtyEvent::Modes(flags)).is_err() {
                log::debug!("pty {pid}: a mode change after its session closed");
            }
        }
        if self.asked && events.unbounded_send(PtyEvent::Visible).is_err() {
            log::debug!("pty {pid}: a visibility query after its session closed");
        }
    }
}

/// The modes as xterm holds them, read as vte reads; alacritty drops 9.
#[derive(Default)]
pub(crate) struct Scanner {
    state: Csi,
    params: Vec<u32>,
    /// Values begun, subparameters too.
    fields: usize,
    /// Past a `:`, whose subparameters the parser's mode sets skip.
    sub: bool,
    pub(super) flags: Flags,
}

impl Scanner {
    /// The modes after `bytes`, when a sequence changed one, and whether it asked for a report.
    pub fn feed(&mut self, bytes: &[u8]) -> News {
        let was = self.flags;
        let mut news = News::default();
        let mut rest = bytes;
        while !rest.is_empty() {
            if self.state == Csi::Ground {
                let Some(at) = rest.iter().position(|&byte| byte == 0x1b) else {
                    break;
                };
                self.state = Csi::Escape;
                rest = &rest[at + 1..];
                continue;
            }
            let byte = rest[0];
            rest = &rest[1..];
            self.state = match (self.state, byte) {
                (_, 0x18 | 0x1a) => Csi::Ground,
                (_, 0x1b) => Csi::Escape,
                // Mid-sequence, C0 runs and DEL is skipped, as in vte.
                (state, 0x00..=0x1f | 0x7f..=0xff) => state,
                (Csi::Escape, b'[') => Csi::Bracket,
                (Csi::Escape, b'c') => {
                    self.flags = Flags::default();
                    Csi::Ground
                }
                (Csi::Bracket, b'?') => {
                    self.params = vec![0];
                    self.fields = 1;
                    self.sub = false;
                    Csi::Private
                }
                (Csi::Private, b'0'..=b'9') => {
                    if !self.sub {
                        let last = self.params.last_mut().expect("a parameter in progress");
                        *last = last
                            .saturating_mul(10)
                            .saturating_add(u32::from(byte - b'0'));
                    }
                    Csi::Private
                }
                (Csi::Private, b':' | b';') if self.fields < PARAMS => {
                    self.fields += 1;
                    self.sub = byte == b':';
                    if !self.sub {
                        self.params.push(0);
                    }
                    Csi::Private
                }
                (Csi::Private, b'h' | b'l') => {
                    for &mode in &self.params {
                        self.flags.apply(mode, byte == b'h');
                    }
                    Csi::Ground
                }
                // DSR: `CSI ? 998 n` asks whether the view stands visible.
                (Csi::Private, b'n') => {
                    news.asked |= self.params == [998];
                    Csi::Ground
                }
                _ => Csi::Ground,
            };
        }
        if self.flags != was {
            news.modes = Some(self.flags);
        }
        news
    }
}

/// The report a program that set mode 2033 hears, and the answer to `CSI ? 998 n`, as Ghostty writes them.
pub(crate) fn visibility(shown: bool) -> &'static [u8] {
    if shown {
        b"\x1b[?999;1n"
    } else {
        b"\x1b[?999;2n"
    }
}
