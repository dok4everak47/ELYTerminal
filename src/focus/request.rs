//! The wire: one JSON line a caller sends, one the app answers, and what a request means for the sessions open.

use serde::{Deserialize, Serialize};

/// What a caller asks for: a session by its terminal, its program, its folder, or the whole table.
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tty: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// The sessions open, not a jump.
    #[serde(default, skip_serializing_if = "no_false")]
    pub list: bool,
}

/// Leaves an ask for the table out of a jump's line.
fn no_false(list: &bool) -> bool {
    !*list
}

impl Request {
    /// Whether it names nothing the app could answer.
    pub fn empty(&self) -> bool {
        !self.list && self.tty.is_none() && self.pid.is_none() && self.folder.is_none()
    }
}

/// Why no session was shown, as the caller reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    /// Nothing open holds that terminal, program or folder, or two do.
    NoSession,
    /// A terminal was named and no session has one yet to answer with.
    NoTty,
    /// The line is not a request this app reads, or it names nothing.
    BadJson,
}

/// One open session, as the resolver sees it.
#[derive(Debug, Clone)]
pub struct Seat {
    /// The program's pid, which is also its terminal's session leader.
    pub pid: u32,
    pub tty: Option<String>,
    pub folder: std::path::PathBuf,
}

/// What the resolver asks the system, which a test answers for itself.
pub trait Terminals {
    /// Whether `pid` still runs.
    fn alive(&self, pid: u32) -> bool;
    /// The session `pid` belongs to, named by its leader's pid.
    fn session_of(&self, pid: u32) -> Option<u32>;
}

/// Picks the session `request` names; anything ambiguous is a refusal, since a wrong jump is worse than none.
pub fn pick(request: &Request, seats: &[Seat], system: &dyn Terminals) -> Result<usize, Why> {
    if let Some(tty) = &request.tty {
        let Some(index) = seats
            .iter()
            .position(|seat| seat.tty.as_deref() == Some(tty.as_str()))
        else {
            // A table that names no terminal cannot tell a stale path from one of its own.
            return Err(if seats.iter().all(|seat| seat.tty.is_none()) {
                Why::NoTty
            } else {
                Why::NoSession
            });
        };
        // A caller's pid guards a terminal number the OS may have handed to a newer session.
        if let Some(pid) = request.pid
            && !owns(pid, &seats[index], system)
        {
            return Err(Why::NoSession);
        }
        return Ok(index);
    }
    if let Some(pid) = request.pid {
        if !runs(pid) {
            return Err(Why::BadJson);
        }
        if let Some(index) = seats.iter().position(|seat| seat.pid == pid) {
            return Ok(index);
        }
        // An agent runs under the session's shell, in the shell's own session.
        if let Some(session) = system.session_of(pid)
            && let Some(index) = seats.iter().position(|seat| seat.pid == session)
        {
            return Ok(index);
        }
        return Err(Why::NoSession);
    }
    if let Some(folder) = &request.folder {
        let asked = std::path::Path::new(folder);
        let mut found = seats
            .iter()
            .enumerate()
            .filter(|(_, seat)| same(&seat.folder, asked))
            .map(|(index, _)| index);
        return match (found.next(), found.next()) {
            (Some(index), None) => Ok(index),
            _ => Err(Why::NoSession),
        };
    }
    Err(Why::BadJson)
}

/// Whether `pid` still belongs to the session `seat` names, rather than to a terminal number it kept after a restart.
fn owns(pid: u32, seat: &Seat, system: &dyn Terminals) -> bool {
    system.alive(pid) && system.session_of(pid) == Some(seat.pid)
}

/// Whether `pid` can name a process at all: the system calls take a signed one.
pub fn runs(pid: u32) -> bool {
    pid > 0 && pid <= i32::MAX as u32
}

/// Whether `seat` is the folder `asked` names: by its path and, where both exist, its real one.
fn same(seat: &std::path::Path, asked: &std::path::Path) -> bool {
    seat == asked
        || matches!(
            (seat.canonicalize(), asked.canonicalize()),
            (Ok(one), Ok(two)) if one == two
        )
}

/// One row of `terminai list`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Listed {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tty: Option<String>,
    pub folder: String,
    pub title: String,
    /// The session the window shows.
    pub focused: bool,
}

/// The app's answer: one line, then the connection closes.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Reply {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<Why>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sessions: Option<Vec<Listed>>,
}

impl Reply {
    pub fn shown(index: usize) -> Self {
        Self {
            ok: true,
            index: Some(index),
            why: None,
            sessions: None,
        }
    }

    pub fn refused(why: Why) -> Self {
        Self {
            ok: false,
            index: None,
            why: Some(why),
            sessions: None,
        }
    }

    pub fn listed(sessions: Vec<Listed>) -> Self {
        Self {
            ok: true,
            index: None,
            why: None,
            sessions: Some(sessions),
        }
    }
}

/// The system's answers, from libc.
#[cfg(unix)]
pub struct System;

#[cfg(unix)]
impl Terminals for System {
    fn alive(&self, pid: u32) -> bool {
        // SAFETY: signal 0 asks of a pid without sending anything; another user's process answers EPERM.
        let asked = unsafe { libc::kill(pid as libc::pid_t, 0) };
        asked == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }

    fn session_of(&self, pid: u32) -> Option<u32> {
        // SAFETY: getsid reads a pid's session and changes nothing.
        let session = unsafe { libc::getsid(pid as libc::pid_t) };
        (session > 0).then_some(session as u32)
    }
}
