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
    Dollar,
    /// After `CSI Ps $`, an ANSI mode rather than a private one.
    AnsiDollar,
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
    /// Mode 2026, when a program began a batch of synchronized updates or ended one.
    pub sync: Option<bool>,
    /// `CSI ? 998 n`: a program asks whether the view stands visible now.
    pub asked: bool,
    /// `CSI Ps $ p`: a program asks whether an ANSI mode is set, its number here.
    pub decrqm: Option<u32>,
    /// `CSI ? 2026 $ p`: a program asks whether the terminal holds a batch of updates.
    pub sync_asked: bool,
}

impl News {
    /// Tells the view what a read changed: the modes, a batch of updates, and a report asked for now.
    pub(super) fn send(self, events: &UnboundedSender<PtyEvent>, pid: u32) {
        if let Some(flags) = self.modes {
            log::info!("pty {pid}: modes {flags:?}");
            if events.unbounded_send(PtyEvent::Modes(flags)).is_err() {
                log::debug!("pty {pid}: a mode change after its session closed");
            }
        }
        if let Some(mode) = self.decrqm
            && events.unbounded_send(PtyEvent::Decrqm(mode)).is_err()
        {
            log::debug!("pty {pid}: a mode question after its session closed");
        }
        if let Some(open) = self.sync
            && events.unbounded_send(PtyEvent::Sync(open)).is_err()
        {
            log::debug!("pty {pid}: a batch change after its session closed");
        }
        if self.asked && events.unbounded_send(PtyEvent::Visible).is_err() {
            log::debug!("pty {pid}: a visibility query after its session closed");
        }
        if self.sync_asked && events.unbounded_send(PtyEvent::SyncQuery).is_err() {
            log::debug!("pty {pid}: a 2026 query after its session closed");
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
    /// Mode 2026: a program holds its screen updates for one batch.
    sync: bool,
    pub(super) flags: Flags,
}

impl Scanner {
    /// The modes after `bytes`, when a sequence changed one, and whether it asked for a report.
    pub fn feed(&mut self, bytes: &[u8]) -> News {
        let was = self.flags;
        let open = self.sync;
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
                (Csi::Escape, b'[') => {
                    self.params = vec![0];
                    self.fields = 1;
                    self.sub = false;
                    Csi::Bracket
                }
                (Csi::Escape, b'c') => {
                    self.flags = Flags::default();
                    self.sync = false;
                    Csi::Ground
                }
                (Csi::Bracket, b'?') => {
                    self.params = vec![0];
                    self.fields = 1;
                    self.sub = false;
                    Csi::Private
                }
                (Csi::Bracket, b'0'..=b'9') => {
                    if !self.sub {
                        let last = self.params.last_mut().expect("a parameter in progress");
                        *last = last
                            .saturating_mul(10)
                            .saturating_add(u32::from(byte - b'0'));
                    }
                    Csi::Bracket
                }
                (Csi::Bracket, b':' | b';') if self.fields < PARAMS => {
                    self.fields += 1;
                    self.sub = byte == b':';
                    if !self.sub {
                        self.params.push(0);
                    }
                    Csi::Bracket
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
                        if mode == 2026 {
                            self.sync = byte == b'h';
                        } else {
                            self.flags.apply(mode, byte == b'h');
                        }
                    }
                    Csi::Ground
                }
                // DSR: `CSI ? 998 n` asks whether the view stands visible.
                (Csi::Private, b'n') => {
                    news.asked |= self.params == [998];
                    Csi::Ground
                }
                // DECRQM: `CSI ? 2026 $ p` asks whether the terminal honors a batch, and
                // `CSI Ps $ p` whether an ANSI mode stands set.
                (Csi::Private, b'$') => Csi::Dollar,
                (Csi::Bracket, b'$') => Csi::AnsiDollar,
                (Csi::Dollar, b'p') => {
                    news.sync_asked |= self.params == [2026];
                    Csi::Ground
                }
                (Csi::AnsiDollar, b'p') => {
                    news.decrqm = self.params.first().copied();
                    Csi::Ground
                }
                _ => Csi::Ground,
            };
        }
        if self.flags != was {
            news.modes = Some(self.flags);
        }
        if self.sync != open {
            news.sync = Some(self.sync);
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

/// The answer to `CSI ? 2026 $ p`, as DECRQM reads it: 1 while a batch stands, 2 when none does.
pub(crate) fn sync_report(open: bool) -> &'static [u8] {
    if open {
        b"\x1b[?2026;1$y"
    } else {
        b"\x1b[?2026;2$y"
    }
}

/// The answer to `CSI Ps $ p`: `Pv` is 1 for a mode set, 2 for one reset, and 2 for every mode the
/// terminal does not track, which xterm calls permanently reset.
pub(crate) fn decrqm(mode: u32, set: Option<bool>) -> Vec<u8> {
    let value = match set {
        Some(true) => 1,
        Some(false) | None => 2,
    };
    format!("\x1b[{mode};{value}$y").into_bytes()
}
