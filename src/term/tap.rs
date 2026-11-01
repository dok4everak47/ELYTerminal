use std::{io, path::PathBuf, sync::Arc};

use alacritty_terminal::{
    event::{OnResize, WindowSize},
    tty::{ChildEvent, EventedPty, EventedReadWrite},
};
use futures::channel::mpsc::UnboundedSender;
use polling::{Event, PollMode, Poller};

use super::{
    marks,
    notify::{self, Kitty},
    prompts::{self, Prompts},
    pty::PtyEvent,
    status,
    titles::{self, Titles},
};

/// The longest OSC body kept; longer ones are dropped whole.
pub(super) const MOST: usize = 4096;

/// The longest kitty graphics APC body kept; the data is base64, so one image spans many of them.
pub(super) const GRAPHIC: usize = 0x1_0000;

/// A pty whose reader shows each byte to its scanners before the parser.
pub(crate) struct Tapped<P> {
    pub inner: P,
    /// The bytes read but not handed over yet, kept from the first graphics sequence on.
    carry: Vec<u8>,
    /// The graphics actions whose own bytes the parser has not read yet; they go when it has.
    pending: Vec<Vec<u8>>,
    scanner: Osc,
    modes: modes::Scanner,
    prompts: Prompts,
    /// Graphics actions held until the parser has read the bytes that came before them, so the cursor stands where the program put it.
    drawings: Vec<Vec<u8>>,
    kitty: Kitty,
    titles: Titles,
    events: UnboundedSender<PtyEvent>,
    pid: u32,
    last: Option<PathBuf>,
}

impl<P> Tapped<P> {
    pub fn new(inner: P, events: UnboundedSender<PtyEvent>, pid: u32) -> Self {
        Self {
            inner,
            carry: Vec::new(),
            pending: Vec::new(),
            scanner: Osc::default(),
            modes: modes::Scanner::default(),
            prompts: Prompts::default(),
            drawings: Vec::new(),
            kitty: Kitty::default(),
            titles: Titles::default(),
            events,
            pid,
            last: None,
        }
    }
}

impl<P: EventedReadWrite> io::Read for Tapped<P> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        // The parser has read what the last read returned, so an image placed before these bytes and after them now stands where the program put it.
        for body in std::mem::take(&mut self.pending) {
            if self
                .events
                .unbounded_send(PtyEvent::Graphics(body))
                .is_err()
            {
                log::debug!(
                    "pty {}: a graphics action after its session closed",
                    self.pid
                );
            }
        }
        if self.carry.is_empty() {
            // What a rewrite adds stays inside the buffer, with room for the held sequence's own.
            let room = buf
                .len()
                .saturating_sub(self.prompts.held() + prompts::SLACK);
            let take = room / prompts::GROWTH;
            if take == 0 {
                return Ok(0);
            }
            let count = self.inner.reader().read(&mut buf[..take])?;
            self.carry.extend_from_slice(&buf[..count]);
        }
        // A soft reset alacritty does not know is spelled out as one it does, in the order the program wrote it.
        if let Some(expanded) = soft::expand(&self.carry) {
            self.carry = expanded;
        }
        // Only the bytes up to the first graphics sequence go out now: the parser must stand where the program put it before the image is placed.
        let cut = drawing(&self.carry)
            .unwrap_or(self.carry.len())
            .min(buf.len());
        let read: Vec<u8> = self.carry.drain(..cut).collect();
        buf[..read.len()].copy_from_slice(&read);
        let read = &buf[..read.len()];
        let (events, pid, last) = (&self.events, self.pid, &mut self.last);
        let (kitty, titles, drawings) = (&mut self.kitty, &mut self.titles, &mut self.drawings);
        self.scanner.feed(read, &mut |found| {
            report(found, events, pid, last, kitty, titles, drawings)
        });
        self.modes.feed(read).send(events, pid);
        let out = self.prompts.pass(read);
        buf[..out.len()].copy_from_slice(out);
        self.pending.append(drawings);
        Ok(out.len())
    }
}

/// Where the first kitty graphics sequence in `bytes` ends, its introducer and body included; none when it holds none whole.
fn drawing(bytes: &[u8]) -> Option<usize> {
    let start = bytes.windows(3).position(|window| window == b"\x1b_G")? + 3;
    let mut at = start;
    while at < bytes.len() {
        match bytes[at] {
            0x07 => return Some(at + 1),
            0x1b if bytes.get(at + 1) == Some(&b'\\') => return Some(at + 2),
            _ => at += 1,
        }
    }
    None
}

/// Sends the session what the scanner found: a full reset, a title, a mark, a program's status or ask, or a folder.
fn report(
    found: Found,
    events: &UnboundedSender<PtyEvent>,
    pid: u32,
    last: &mut Option<PathBuf>,
    kitty: &mut Kitty,
    titles: &mut Titles,
    drawings: &mut Vec<Vec<u8>>,
) {
    let event = match found {
        // Held back: the cursor itself comes from what the grid read, which this read carries.
        Found::Graphics(body) => {
            drawings.push(body.to_vec());
            return;
        }
        Found::CellSize => PtyEvent::CellSize,
        Found::Version => PtyEvent::Version,
        Found::Reset => {
            log::debug!("pty {pid}: a full reset");
            titles.reset();
            // The images found before it are gone with it, as the terminal it resets is.
            drawings.clear();
            PtyEvent::Reset
        }
        Found::Push => {
            titles.push();
            return;
        }
        Found::Pop => match titles.pop() {
            Some(title) => PtyEvent::Title(title),
            None => return,
        },
        Found::Osc(body, length) => {
            if let Some(mark) = body.strip_prefix(b"133;").and_then(marks::read) {
                log::debug!("pty {pid}: {mark:?}");
                PtyEvent::Mark(mark)
            } else if let Some(status) = body
                .strip_prefix(b"7501;")
                .and_then(|rest| status::read(rest, length))
            {
                log::debug!("pty {pid}: {status:?}");
                PtyEvent::Status(status)
            } else if let Some(ask) = ask(body, kitty) {
                log::debug!("pty {pid}: {ask:?}");
                PtyEvent::Ask(ask)
            } else if let Some(folder) = body.strip_prefix(b"7;").and_then(folder) {
                if last.as_ref() == Some(&folder) {
                    log::debug!("pty {pid}: folder {} again", folder.display());
                } else {
                    log::info!("pty {pid}: folder {}", folder.display());
                    *last = Some(folder.clone());
                }
                PtyEvent::Folder(folder)
            } else if let Some(rest) = body
                .strip_prefix(b"0;")
                .or_else(|| body.strip_prefix(b"2;"))
            {
                PtyEvent::Title(titles.set(rest))
            } else {
                return;
            }
        }
    };
    if events.unbounded_send(event).is_err() {
        log::debug!("pty {pid}: an event after its session closed");
    }
}

/// A notification or progress an OSC 99, 777 or 9 body asks for.
fn ask(body: &[u8], kitty: &mut Kitty) -> Option<notify::Ask> {
    if let Some(rest) = body.strip_prefix(b"99;") {
        kitty.read(rest)
    } else if let Some(rest) = body.strip_prefix(b"777;") {
        notify::rxvt(rest)
    } else {
        body.strip_prefix(b"9;").and_then(notify::nine)
    }
}

impl<P: EventedReadWrite> EventedReadWrite for Tapped<P> {
    type Reader = Self;
    type Writer = P::Writer;

    unsafe fn register(
        &mut self,
        poll: &Arc<Poller>,
        event: Event,
        mode: PollMode,
    ) -> io::Result<()> {
        unsafe { self.inner.register(poll, event, mode) }
    }

    fn reregister(&mut self, poll: &Arc<Poller>, event: Event, mode: PollMode) -> io::Result<()> {
        self.inner.reregister(poll, event, mode)
    }

    fn deregister(&mut self, poll: &Arc<Poller>) -> io::Result<()> {
        self.inner.deregister(poll)
    }

    fn reader(&mut self) -> &mut Self {
        self
    }

    fn writer(&mut self) -> &mut P::Writer {
        self.inner.writer()
    }
}

impl<P: EventedPty> EventedPty for Tapped<P> {
    fn next_child_event(&mut self) -> Option<ChildEvent> {
        self.inner.next_child_event()
    }
}

impl<P: OnResize> OnResize for Tapped<P> {
    fn on_resize(&mut self, size: WindowSize) {
        self.inner.on_resize(size);
    }
}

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
                    if self.fields == 1 {
                        self.first = self.first.map(|first| {
                            first
                                .saturating_mul(10)
                                .saturating_add(u32::from(byte - b'0'))
                        });
                    }
                    State::Csi
                }
                (State::Csi, b';' | b':') => {
                    self.fields += 1;
                    State::Csi
                }
                (State::Csi, b't') => {
                    match self.first.filter(|_| self.fields <= PARAMS) {
                        Some(22) => found(Found::Push),
                        Some(23) => found(Found::Pop),
                        // 16 t asks the cell's size in pixels.
                        Some(16) if self.private.is_none() && !self.intermediate => {
                            found(Found::CellSize)
                        }
                        _ => {}
                    }
                    State::Ground
                }
                // `CSI > q` asks the terminal's name and version; DECSCUSR's `CSI 6 SP q` is not it.
                (State::Csi, b'q') if self.private == Some(b'>') => {
                    found(Found::Version);
                    State::Ground
                }
                (State::Csi, 0x40..=0x7e) => State::Ground,
                // A private marker or an intermediate makes another sequence.
                (State::Csi, b'<' | b'=' | b'>' | b'?') => {
                    self.first = None;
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

/// The most values, subparameters too, one sequence holds before vte drops it.
const PARAMS: usize = 32;

/// The local folder an OSC 7 names, under `file://` or kitty's `kitty-shell-cwd://`; another host's folder is none.
pub(crate) fn folder(body: &[u8]) -> Option<PathBuf> {
    let (rest, encoded) = if let Some(rest) = body.strip_prefix(b"file://") {
        (rest, true)
    } else if let Some(rest) = body.strip_prefix(b"kitty-shell-cwd://") {
        (rest, false)
    } else {
        log::warn!(
            "pty: OSC 7 without file:// or kitty-shell-cwd:// ({})",
            String::from_utf8_lossy(body)
        );
        return None;
    };
    let slash = rest.iter().position(|&byte| byte == b'/')?;
    let host = String::from_utf8_lossy(&rest[..slash]);
    let local = gethostname::gethostname();
    if !(host.is_empty()
        || host.eq_ignore_ascii_case("localhost")
        || local
            .to_str()
            .is_some_and(|name| host.eq_ignore_ascii_case(name)))
    {
        log::debug!("pty: OSC 7 from host {host}, not this one");
        return None;
    }
    // Kitty's scheme carries `$PWD` as it stands; only `file://` is a percent-encoded URI.
    let path = if encoded {
        decode(&rest[slash..])
    } else {
        std::str::from_utf8(&rest[slash..]).ok().map(str::to_owned)
    };
    let Some(path) = path else {
        log::warn!(
            "pty: OSC 7 path is not UTF-8 ({})",
            String::from_utf8_lossy(&rest[slash..])
        );
        return None;
    };
    Some(PathBuf::from(path))
}

fn decode(bytes: &[u8]) -> Option<String> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = bytes
            .get(at + 1..at + 3)
            .and_then(|two| std::str::from_utf8(two).ok())
            .and_then(|two| u8::from_str_radix(two, 16).ok());
        match (bytes[at], hex) {
            (b'%', Some(value)) => {
                out.push(value);
                at += 3;
            }
            (byte, _) => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

mod modes;
mod soft;
#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) use modes::Scanner;
pub(crate) use modes::{Flags, visibility};
