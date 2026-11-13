//! `terminai focus`: the caller's side, which says what happened in its exit code.

use std::{
    env,
    ffi::{OsStr, OsString},
    io::{self, BufRead as _, BufReader, Write as _},
    os::unix::net::UnixStream,
    time::Duration,
};

use super::{Reply, Request, Why, socket_path};

/// How long the caller waits for the app's answer.
const ANSWER: Duration = Duration::from_secs(1);

/// Runs `terminai focus …`; None opens the app.
pub fn run() -> Option<i32> {
    let mut args = env::args_os().skip(1);
    if args.next().as_deref() != Some(OsStr::new("focus")) {
        return None;
    }
    let (request, json) = match parse(args) {
        Ok(parsed) => parsed,
        Err(said) => {
            eprintln!("terminai focus: {said}");
            return Some(3);
        }
    };
    let reply = match ask(&request) {
        Ok(reply) => reply,
        Err(error) => {
            eprintln!("terminai focus: {error}");
            return Some(2);
        }
    };
    if let Some(sessions) = &reply.sessions {
        if json {
            match serde_json::to_string_pretty(sessions) {
                Ok(body) => println!("{body}"),
                Err(error) => {
                    eprintln!("terminai focus: cannot write the list: {error}");
                    return Some(2);
                }
            }
        } else {
            for session in sessions {
                println!(
                    "{}  {}  {}  {}",
                    session.index,
                    session.tty.as_deref().unwrap_or("-"),
                    session.pid,
                    session.folder
                );
            }
        }
        return Some(0);
    }
    if reply.ok {
        return Some(0);
    }
    // A malformed request is the caller's bug; a session the app cannot name is a fallback, not a fault.
    Some(match reply.why {
        Some(Why::BadJson) => 3,
        _ => 1,
    })
}

/// Reads the arguments into the request they name and whether the list is to be JSON.
fn parse(args: impl Iterator<Item = OsString>) -> Result<(Request, bool), String> {
    let mut request = Request::default();
    let mut json = false;
    let mut args = args;
    while let Some(arg) = args.next() {
        let Some(flag) = arg.to_str() else {
            return Err(format!("{arg:?} is not text"));
        };
        match flag {
            "--tty" => request.tty = Some(value(&mut args, flag)?),
            "--folder" => request.folder = Some(value(&mut args, flag)?),
            "--pid" => {
                let given = value(&mut args, flag)?;
                let pid = given
                    .parse()
                    .map_err(|_| format!("--pid takes a number, not {given}"))?;
                request.pid = Some(pid);
            }
            "--list" => request.list = true,
            "--json" => {
                request.list = true;
                json = true;
            }
            other => return Err(format!("{other} names nothing to do")),
        }
    }
    if request.empty() {
        return Err("name a session: --tty, --pid or --folder, or ask --list".into());
    }
    Ok((request, json))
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
