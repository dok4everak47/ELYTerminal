//! `terminai focus` and `terminai list`: the caller's side, which says what happened in its exit code.

use std::{
    env,
    ffi::{OsStr, OsString},
    io::{self, BufRead as _, BufReader, Write as _},
    os::unix::{fs::MetadataExt as _, net::UnixStream},
    time::Duration,
};

use super::{Listed, Reply, Request, Why, socket_path};
use crate::sessions::one_line;

/// How long the caller waits for the app's answer.
const ANSWER: Duration = Duration::from_secs(1);

/// Runs `terminai focus …` or `terminai list …`; None opens the app.
pub fn run() -> Option<i32> {
    let mut args = env::args_os().skip(1);
    let mode = args.next()?;
    if mode == OsStr::new("focus") {
        return Some(focus(args));
    }
    if mode == OsStr::new("list") {
        return Some(list(args));
    }
    None
}

/// Shows the session the arguments name: 0 when it showed, 1 when none holds it, 2 when no
/// app answers, and 3 when the request is the caller's own mistake.
fn focus(args: impl Iterator<Item = OsString>) -> i32 {
    let request = match parse_focus(args) {
        Ok(request) => request,
        Err(said) => {
            eprintln!("terminai focus: {said}");
            return 3;
        }
    };
    let reply = match ask(&request) {
        Ok(reply) => reply,
        Err(error) => {
            eprintln!("terminai focus: {error}");
            return 2;
        }
    };
    if reply.ok {
        return 0;
    }
    // A malformed request is the caller's bug; a session the app cannot name is a fallback, not a fault.
    match reply.why {
        Some(Why::BadJson) => 3,
        _ => 1,
    }
}

/// Names every open session, as lines or as JSON: 0 when the app answered, 2 when it did not.
fn list(args: impl Iterator<Item = OsString>) -> i32 {
    let json = match parse_list(args) {
        Ok(json) => json,
        Err(said) => {
            eprintln!("terminai list: {said}");
            return 3;
        }
    };
    let request = Request {
        list: true,
        ..Default::default()
    };
    let reply = match ask(&request) {
        Ok(reply) => reply,
        Err(error) => {
            eprintln!("terminai list: {error}");
            return 2;
        }
    };
    let Some(sessions) = reply.sessions else {
        eprintln!("terminai list: the app answered with a jump, not a list");
        return 2;
    };
    match print_list(&sessions, json) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("terminai list: cannot write the list: {error}");
            2
        }
    }
}

fn print_list(sessions: &[Listed], json: bool) -> io::Result<()> {
    if json {
        let body = serde_json::to_string_pretty(sessions)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        println!("{body}");
        return Ok(());
    }
    for session in sessions {
        println!("{}", line(session));
    }
    Ok(())
}

/// A session as one line, its labels on one line each so no name reaches the caller's terminal as an escape.
fn line(session: &Listed) -> String {
    format!(
        "{}  {}  {}  {}",
        if session.focused { "*" } else { "-" },
        session.tty.as_deref().unwrap_or("-"),
        one_line(&session.folder),
        one_line(&session.title)
    )
}

/// Reads the arguments a jump names.
fn parse_focus(args: impl Iterator<Item = OsString>) -> Result<Request, String> {
    let mut request = Request::default();
    let mut args = args;
    while let Some(arg) = args.next() {
        let Some(flag) = arg.to_str() else {
            return Err(format!("{arg:?} is not text"));
        };
        match flag {
            "--tty" => request.tty = Some(value(&mut args, flag)?),
            "--folder" => request.folder = Some(absolute(&value(&mut args, flag)?)?),
            "--pid" => {
                let given = value(&mut args, flag)?;
                let pid: u32 = given
                    .parse()
                    .map_err(|_| format!("--pid takes a number, not {given}"))?;
                if !super::runs(pid) {
                    return Err(format!("--pid takes a running process's id, not {pid}"));
                }
                request.pid = Some(pid);
            }
            other => return Err(format!("{other} names nothing to do")),
        }
    }
    if request.empty() {
        return Err("name a session: --tty, --pid or --folder".into());
    }
    Ok(request)
}

/// Reads `--json`, which the list alone takes.
fn parse_list(args: impl Iterator<Item = OsString>) -> Result<bool, String> {
    let mut json = false;
    for arg in args {
        match arg.to_str() {
            Some("--json") => json = true,
            Some(other) => return Err(format!("{other} names nothing to do")),
            None => return Err(format!("{arg:?} is not text")),
        }
    }
    Ok(json)
}

/// The folder as an absolute path, so the app reads the one the caller meant.
fn absolute(given: &str) -> Result<String, String> {
    let full = std::path::absolute(given).map_err(|error| format!("--folder {given}: {error}"))?;
    full.into_os_string()
        .into_string()
        .map_err(|_| format!("--folder {given} is not text"))
}

fn value(args: &mut impl Iterator<Item = OsString>, flag: &str) -> Result<String, String> {
    match args.next() {
        Some(value) => value
            .into_string()
            .map_err(|value| format!("{flag} takes text, not {value:?}")),
        None => Err(format!("{flag} takes a value")),
    }
}

/// Sends the request and reads the answer, one line each way.
fn ask(request: &Request) -> io::Result<Reply> {
    let path = socket_path();
    // A socket another user planted is no app of this user's to ask.
    if let Ok(meta) = std::fs::symlink_metadata(&path) {
        // SAFETY: geteuid reads the process's own credentials.
        let mine = unsafe { libc::geteuid() };
        if meta.uid() != mine {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("{} belongs to another user", path.display()),
            ));
        }
    }
    let mut stream = UnixStream::connect(&path).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("no app answers on {}: {error}", path.display()),
        )
    })?;
    stream.set_read_timeout(Some(ANSWER))?;
    stream.set_write_timeout(Some(ANSWER))?;
    let mut body = serde_json::to_string(request)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    body.push('\n');
    stream.write_all(body.as_bytes())?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line)?;
    if line.trim().is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "the app closed without an answer",
        ));
    }
    serde_json::from_str(line.trim()).map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("the app's answer does not read: {error}"),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_keeps_each_label_on_one_line() {
        let listed = Listed {
            tty: Some("/dev/ttys004".into()),
            folder: "/x/y".into(),
            title: "a\u{1b}[2Jb".into(),
            focused: true,
        };
        assert_eq!(super::line(&listed), "*  /dev/ttys004  /x/y  a␛[2Jb");
    }

    #[test]
    fn a_folder_is_read_absolutely() {
        // A folder that is not there still names itself, so the app answers no session, not the CLI a refusal.
        let said = super::absolute("/no/such/folder/at/all").expect("a path");
        assert_eq!(said, "/no/such/folder/at/all");
        let here = super::absolute(".").expect("a path");
        assert_eq!(
            std::path::Path::new(&here),
            std::env::current_dir().expect("a folder")
        );
    }

    #[test]
    fn a_session_without_a_terminal_shows_a_dash() {
        let listed = Listed {
            tty: None,
            folder: "/z".into(),
            title: "vim".into(),
            focused: false,
        };
        assert_eq!(super::line(&listed), "-  -  /z  vim");
    }
}
