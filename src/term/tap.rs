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
    titles::Titles,
};

/// The longest OSC body kept; longer ones are dropped whole.
pub(super) const MOST: usize = 4096;
/// The most values, subparameters too, a CSI's parameters keep.
pub(super) const PARAMS: usize = 32;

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
        Found::ScreenChars => PtyEvent::ScreenChars,
        Found::CursorPage => PtyEvent::CursorPage,
        Found::ResizeWindow { rows, columns } => PtyEvent::ResizeWindow(rows, columns),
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
            } else if let Some(report) = body.strip_prefix(b"7577;") {
                PtyEvent::Resume(report.to_vec())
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
mod scanner;
mod soft;
#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) use modes::Scanner;
pub(crate) use modes::{Flags, decrqm, sync_report, visibility};
pub(crate) use scanner::{Found, Osc};

/// The answer to `CSI 19 t`: the screen's size in characters, as xterm writes `CSI 9 t`.
pub(crate) fn screen_chars(rows: usize, columns: usize) -> Vec<u8> {
    format!("\x1b[9;{rows};{columns}t").into_bytes()
}

/// The answer to `CSI ? 6 n`, DECXCPR: the cursor's row and column, one-based, and page one.
pub(crate) fn cursor_page(row: i32, column: usize) -> Vec<u8> {
    format!("\x1b[?{};{};1R", row.max(0) + 1, column + 1).into_bytes()
}
