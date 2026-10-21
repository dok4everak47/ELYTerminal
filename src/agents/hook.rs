//! The `hook` mode: an agent reports what it is doing to its terminal, OSC 7501.

use std::{
    env,
    ffi::OsStr,
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, Read, Write},
    os::{
        fd::AsRawFd,
        unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::Value;

use super::pour;

/// ELYTerminal sets this in every session, so the hooks stay quiet in other terminals.
const MARK: &str = "ELYT_HOOK";

/// The agents that name this program, in their config or their plugin.
pub const AGENTS: [&str; 3] = ["claude", "codex", "hermes"];

/// The kind of question a blocked record waits for, as the hover names it.
type Kind = &'static str;

/// What one event says about its agent.
#[derive(Debug, PartialEq, Eq)]
struct Record {
    state: &'static str,
    kind: Option<Kind>,
    title: Option<String>,
    msg: Option<String>,
}

impl Record {
    fn state(state: &'static str) -> Self {
        Self {
            state,
            kind: None,
            title: None,
            msg: None,
        }
    }

    fn kind(mut self, kind: Kind) -> Self {
        self.kind = Some(kind);
        self
    }

    fn title(mut self, title: Option<String>) -> Self {
        self.title = title;
        self
    }

    fn msg(mut self, msg: Option<String>) -> Self {
        self.msg = msg;
        self
    }
}

/// Runs a hook when the app was started as one; None opens the app.
pub fn run() -> Option<i32> {
    let mut args = env::args_os().skip(1);
    if args.next().as_deref() != Some(OsStr::new("hook")) {
        return None;
    }
    let agent = args.next().map(|arg| arg.to_string_lossy().into_owned());
    let event = args.next().map(|arg| arg.to_string_lossy().into_owned());
    let (Some(agent), Some(event)) = (agent, event) else {
        eprintln!("elyterminal hook: needs an agent and an event");
        // Not 2: an agent reads 2 as its hook's decision to block.
        return Some(1);
    };
    // No session of this app set the mark: the agent runs in another terminal.
    if env::var_os(MARK).as_deref() != Some(OsStr::new("1")) {
        return Some(0);
    }
    if !AGENTS.contains(&agent.as_str()) {
        eprintln!("elyterminal hook: {agent} is no agent this program knows");
        return Some(0);
    }
    let mut payload = String::new();
    if let Err(error) = io::stdin().read_to_string(&mut payload) {
        eprintln!("elyterminal hook: cannot read the payload: {error}");
        return Some(0);
    }
    let payload = match serde_json::from_str(&payload) {
        Ok(payload) => payload,
        // A report of state alone is still right; only its text goes missing.
        Err(error) => {
            eprintln!("elyterminal hook: the payload is no JSON: {error}");
            Value::Null
        }
    };
    let Some(mut reading) = reading(&event, &payload) else {
        return Some(0);
    };
    let Some(mut tty) = tty() else {
        eprintln!("elyterminal hook: no terminal to report to");
        return Some(0);
    };
    // Only a job of its own, holding the terminal, speaks for its app; a daemon's report still lands.
    let (foreground, leading) = standing(&tty);
    let group = leading.then(|| unsafe { libc::getpgrp() });
    // A background child shares the session's state file with the shell, so only a job of its own keeps it.
    if leading || foreground <= 0 {
        keep(&agent, &event, &payload, &mut reading);
    }
    // The report names the writer's own group only when it leads.
    if let Err(error) = tty.write_all(sequence(&agent, &reading, group).as_bytes()) {
        eprintln!("elyterminal hook: cannot write the report: {error}");
    }
    Some(0)
}

/// The terminal's foreground group, and whether this process leads it: a background child shares the session's group.
fn standing(tty: &File) -> (i32, bool) {
    let (group, session) = unsafe { (libc::getpgrp(), libc::getsid(0)) };
    let foreground = unsafe { libc::tcgetpgrp(tty.as_raw_fd()) };
    if foreground < 0 {
        let error = io::Error::last_os_error();
        eprintln!("elyterminal hook: cannot read the terminal's foreground: {error}");
    }
    let leads = group != session && foreground > 0 && foreground == group;
    (foreground, leads)
}

/// The session's remembered fields, in a file named by its agent and id.
#[derive(Default)]
struct Kept {
    title: Option<String>,
    msg: Option<String>,
}

/// Carries the prompt and the last action across a session's reports, which replace whole.
fn keep(agent: &str, event: &str, payload: &Value, record: &mut Record) {
    let Some(file) = state_file(agent, payload) else {
        return;
    };
    let Some(_lock) = held(&file.with_extension("lock")) else {
        return;
    };
    match event {
        "UserPromptSubmit" => save(&file, record.title.clone(), record.msg.clone()),
        "SessionEnd" => match fs::remove_file(&file) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => eprintln!("elyterminal hook: cannot forget the prompt: {error}"),
        },
        _ => {
            let kept = load(&file);
            // Only a prompt is the task; a permission's words are its message.
            record.title = kept.title.clone();
            if record.msg.is_none() {
                record.msg = kept.msg.clone();
            }
            save(&file, record.title.clone(), record.msg.clone());
        }
    }
}

/// The file a session's prompt waits in: its agent and id, else its terminal.
fn state_file(agent: &str, payload: &Value) -> Option<PathBuf> {
    let named = payload
        .get("session_id")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .or_else(|| env::var("ELYT_TTY").ok())?;
    let safe: String = {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut safe = String::with_capacity(named.len() * 2);
        for byte in named.bytes() {
            safe.push(HEX[(byte >> 4) as usize] as char);
            safe.push(HEX[(byte & 0xf) as usize] as char);
        }
        safe
    };
    Some(state_dir()?.join(format!("{agent}-{safe}")))
}

/// The folder the prompts wait in, this user's alone: no other may read one or plant a link.
fn state_dir() -> Option<PathBuf> {
    let dir = env::temp_dir().join(format!(
        "elyterminal-hooks-{}",
        // SAFETY: geteuid reads the process's own credentials.
        unsafe { libc::geteuid() }
    ));
    for round in 0..2 {
        match fs::symlink_metadata(&dir) {
            Ok(meta) if meta.is_dir() => return private(dir),
            Ok(_) => {
                eprintln!("elyterminal hook: {} is no folder", dir.display());
                return None;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                match DirBuilder::new().mode(0o700).create(&dir) {
                    Ok(()) => return private(dir),
                    // Another hook made it first: look at what it made.
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists && round == 0 => {}
                    Err(error) => {
                        eprintln!("elyterminal hook: cannot make {}: {error}", dir.display());
                        return None;
                    }
                }
            }
            Err(error) => {
                eprintln!(
                    "elyterminal hook: cannot look at {}: {error}",
                    dir.display()
                );
                return None;
            }
        }
    }
    None
}

/// `dir` at 0700, which the umask may have stripped; none when it cannot be kept private.
fn private(dir: PathBuf) -> Option<PathBuf> {
    let at = dir.display();
    match fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)) {
        Ok(()) => Some(dir),
        Err(error) => {
            eprintln!("elyterminal hook: {at} stays unprivate: {error}");
            None
        }
    }
}

/// Holds one session's lock, so a hook's read and write do not meet another's.
struct Held(File);

impl Drop for Held {
    fn drop(&mut self) {
        // SAFETY: the file is open, and unlocking a lock this process holds is safe.
        unsafe {
            libc::flock(self.0.as_raw_fd(), libc::LOCK_UN);
        }
    }
}

/// Takes the lock on `file`, waiting for the hook that holds it.
fn held(file: &Path) -> Option<Held> {
    let lock = match OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(file)
    {
        Ok(lock) => lock,
        Err(error) => {
            eprintln!("elyterminal hook: cannot lock {}: {error}", file.display());
            return None;
        }
    };
    // The umask may strip bits: the lock gets the mode asked for, or it cannot be used again.
    if let Err(error) = lock.set_permissions(fs::Permissions::from_mode(0o600)) {
        eprintln!(
            "elyterminal hook: cannot keep {} private: {error}",
            file.display()
        );
        return None;
    }
    // SAFETY: flock on an open file descriptor, which it never closes.
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } != 0 {
        eprintln!(
            "elyterminal hook: cannot lock {}: {}",
            file.display(),
            io::Error::last_os_error()
        );
        return None;
    }
    Some(Held(lock))
}

/// Writes a session's fields whole, one per line, through a file of its own.
fn save(file: &Path, title: Option<String>, msg: Option<String>) {
    if title.is_none() && msg.is_none() {
        return;
    }
    let text = format!(
        "{}\n{}\n",
        title.unwrap_or_default(),
        msg.unwrap_or_default()
    );
    let (temp, mut temp_file) = match pour(file, 0o600) {
        Ok(poured) => poured,
        Err(error) => {
            eprintln!("elyterminal hook: cannot keep the prompt: {error:#}");
            return;
        }
    };
    let wrote = temp_file
        .write_all(text.as_bytes())
        .and_then(|()| temp_file.sync_all());
    drop(temp_file);
    if let Err(error) = wrote {
        eprintln!("elyterminal hook: cannot keep the prompt: {error}");
        let _ = fs::remove_file(&temp);
        return;
    }
    if let Err(error) = fs::rename(&temp, file) {
        eprintln!("elyterminal hook: cannot keep the prompt: {error}");
        let _ = fs::remove_file(&temp);
    }
}

/// A session's fields, as its last report left them.
fn load(file: &Path) -> Kept {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Kept::default(),
        Err(error) => {
            eprintln!("elyterminal hook: cannot read the prompt: {error}");
            return Kept::default();
        }
    };
    let text = text.strip_suffix('\n').unwrap_or(&text);
    let (title, msg) = text.split_once('\n').unwrap_or((text, ""));
    let field = |text: &str| {
        Some(text)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
    };
    Kept {
        title: field(title),
        msg: field(msg),
    }
}

/// What `event` reports, or none when it says nothing about the agent's state.
fn reading(event: &str, payload: &Value) -> Option<Record> {
    match event {
        "SessionStart" => Some(Record::state("idle")),
        "UserPromptSubmit" => Some(
            Record::state("working")
                .title(text(payload, &["prompt", "user_message"]).map(|prompt| clip(&prompt, 192))),
        ),
        "PreToolUse" | "PostToolUse" => Some(Record::state("working").msg(tool(payload))),
        "PostToolUseFailure" => Some(
            Record::state("working")
                .msg(tool(payload).map(|tool| clip(&format!("{tool} failed"), 120))),
        ),
        "PermissionRequest" => Some(
            Record::state("blocked")
                .kind("permission")
                .msg(tool(payload)),
        ),
        "Notification" => match text(payload, &["notification_type"]).as_deref() {
            Some("permission_prompt") => Some(
                Record::state("blocked")
                    .kind("permission")
                    .msg(text(payload, &["message"]).map(|message| clip(&message, 120))),
            ),
            Some("elicitation_dialog") => Some(
                Record::state("blocked")
                    .kind("question")
                    .msg(text(payload, &["message"]).map(|message| clip(&message, 120))),
            ),
            Some("idle_prompt") => Some(Record::state("done")),
            _ => None,
        },
        "Stop" | "Interrupt" => Some(Record::state("done")),
        "StopFailure" => Some(Record::state("error")),
        "SessionEnd" => Some(Record::state("clear")),
        _ => None,
    }
}

/// The first of `keys` whose value is a string.
fn text(payload: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|key| payload.get(*key).and_then(Value::as_str))
        .map(str::to_owned)
}

/// What a tool call is doing: its name and the argument worth naming, on one line.
fn tool(payload: &Value) -> Option<String> {
    let tool = text(payload, &["tool_name"])?;
    let argument = payload.get("tool_input").and_then(|input| {
        text(
            input,
            &[
                "command",
                "cmd",
                "file_path",
                "path",
                "url",
                "pattern",
                "query",
                "description",
            ],
        )
    });
    let said = match argument {
        Some(argument) => format!("{tool}: {argument}"),
        None => tool,
    };
    Some(clip(&said, 120))
}

/// `text` on one line, its controls as spaces, cut at `limit` bytes on a character edge.
fn clip(text: &str, limit: usize) -> String {
    let flat: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let words = flat.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut clipped = String::new();
    for c in words.chars() {
        if clipped.len() + c.len_utf8() > limit {
            break;
        }
        clipped.push(c);
    }
    clipped
}

/// The OSC 7501 sequence for one record of `agent`, its texts base64, its writer's group when it leads.
fn sequence(agent: &str, record: &Record, group: Option<i32>) -> String {
    let kind = record.kind.map_or(String::new(), |k| format!(":kind={k}"));
    let pgrp = group.map_or(String::new(), |g| format!(":pgrp={g}"));
    let mut body = format!("state={}{kind}:id={agent}:app={agent}{pgrp}", record.state);
    for (key, text) in [("title", &record.title), ("msg", &record.msg)] {
        if let Some(text) = text.as_ref().filter(|text| !text.is_empty()) {
            body.push_str(&format!(":{key}={}", STANDARD.encode(text)));
        }
    }
    format!("\x1b]7501;{body}\x1b\\")
}

/// A writable terminal: this process's, the session's, or that of the process that started it.
fn tty() -> Option<File> {
    // The agent's own: inside tmux that is tmux's, which passes the report on.
    if let Ok(file) = terminal(Path::new("/dev/tty")) {
        return Some(file);
    }
    if let Some(bound) = env::var_os("ELYT_TTY") {
        let path = PathBuf::from(&bound);
        match terminal(&path) {
            Ok(file) => return Some(file),
            Err(error) => eprintln!("elyterminal hook: no {}: {error}", path.display()),
        }
    }
    // A daemon's hooks have no terminal; the process that started it may.
    let mut pid = std::os::unix::process::parent_id();
    for _ in 0..8 {
        if pid <= 1 {
            break;
        }
        let output = Command::new("ps")
            .args(["-o", "ppid=,tty=", "-p", &pid.to_string()])
            .stderr(Stdio::null())
            .output()
            .inspect_err(|error| eprintln!("elyterminal hook: cannot ask ps: {error}"))
            .ok()?;
        // A ps that exits non-zero names no parent, and says so.
        if !output.status.success() {
            let code = output.status.code().unwrap_or(-1);
            eprintln!("elyterminal hook: ps exits {code} for {pid}");
            break;
        }
        let Some((parent, name)) = shown(&output.stdout) else {
            break;
        };
        if let Some(file) = name.and_then(|name| terminal(&PathBuf::from("/dev").join(name)).ok()) {
            return Some(file);
        }
        pid = parent;
    }
    None
}

/// Opens a terminal without waiting: a tty whose window has gone, or a fifo, would hold the agent.
fn terminal(path: &Path) -> io::Result<File> {
    const OPEN: i32 = libc::O_NONBLOCK | libc::O_NOCTTY;
    OpenOptions::new().write(true).custom_flags(OPEN).open(path)
}

/// The parent and terminal `ps` shows for one process, `??` naming no terminal.
fn shown(stdout: &[u8]) -> Option<(u32, Option<String>)> {
    let shown = String::from_utf8_lossy(stdout);
    let mut fields = shown.split_whitespace();
    let parent = fields.next()?.parse().ok()?;
    let name = fields
        .next()
        .filter(|name| *name != "??" && *name != "?")
        .map(str::to_owned);
    Some((parent, name))
}

#[cfg(test)]
mod tests;
