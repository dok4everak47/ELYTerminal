//! The `hook` mode: an agent reports what it is doing to its terminal, OSC 7501.

use std::{
    env,
    ffi::OsStr,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::Value;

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
    // A record replaces the last whole, so the prompt waits here for the events that follow it.
    keep(&event, &payload, &mut reading);
    let Some(mut tty) = tty() else {
        eprintln!("elyterminal hook: no terminal to report to");
        return Some(0);
    };
    if let Err(error) = tty.write_all(sequence(&agent, &reading).as_bytes()) {
        eprintln!("elyterminal hook: cannot write the report: {error}");
    }
    Some(0)
}

/// The session's remembered fields, in a file named by its id or its terminal.
#[derive(Default)]
struct Kept {
    title: Option<String>,
    msg: Option<String>,
}

/// Carries the prompt and the last action across a session's reports, which replace whole.
fn keep(event: &str, payload: &Value, record: &mut Record) {
    let Some(file) = state_file(payload) else {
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
            if record.title.is_none() {
                record.title = kept.title.clone();
            }
            if record.msg.is_none() {
                record.msg = kept.msg.clone();
            }
            save(
                &file,
                record.title.clone().or(kept.title),
                record.msg.clone().or(kept.msg),
            );
        }
    }
}

/// The file a session's prompt waits in: its id when it names one, else its terminal.
fn state_file(payload: &Value) -> Option<PathBuf> {
    let named = payload
        .get("session_id")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(|| env::var("ELYT_TTY").ok())?;
    let safe: String = named
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    Some(env::temp_dir().join("elyterminal-hooks").join(safe))
}

/// Writes a session's fields, one per line; an error is said and no more.
fn save(file: &Path, title: Option<String>, msg: Option<String>) {
    if title.is_none() && msg.is_none() {
        return;
    }
    if let Some(folder) = file.parent()
        && let Err(error) = fs::create_dir_all(folder)
    {
        eprintln!("elyterminal hook: cannot keep the prompt: {error}");
        return;
    }
    let text = format!(
        "{}\n{}\n",
        title.unwrap_or_default(),
        msg.unwrap_or_default()
    );
    if let Err(error) = fs::write(file, text) {
        eprintln!("elyterminal hook: cannot keep the prompt: {error}");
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
                    .title(text(payload, &["message"]).map(|message| clip(&message, 192))),
            ),
            Some("elicitation_dialog") => Some(
                Record::state("blocked")
                    .kind("question")
                    .title(text(payload, &["message"]).map(|message| clip(&message, 192))),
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

/// The OSC 7501 sequence for one record of `agent`, its texts base64.
fn sequence(agent: &str, record: &Record) -> String {
    let mut body = format!("state={}", record.state);
    if let Some(kind) = record.kind {
        body.push_str(&format!(":kind={kind}"));
    }
    body.push_str(&format!(":id={agent}:app={agent}"));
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
    if let Ok(file) = OpenOptions::new().write(true).open("/dev/tty") {
        return Some(file);
    }
    if let Some(bound) = env::var_os("ELYT_TTY") {
        let path = PathBuf::from(&bound);
        match OpenOptions::new().write(true).open(&path) {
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
        let output = match Command::new("ps")
            .args(["-o", "ppid=,tty=", "-p", &pid.to_string()])
            .stderr(Stdio::null())
            .output()
        {
            Ok(output) => output,
            Err(error) => {
                eprintln!("elyterminal hook: cannot ask ps: {error}");
                return None;
            }
        };
        let Some((parent, name)) = shown(&output.stdout) else {
            break;
        };
        if let Some(name) = name {
            let path = PathBuf::from("/dev").join(name);
            if let Ok(file) = OpenOptions::new().write(true).open(path) {
                return Some(file);
            }
        }
        pid = parent;
    }
    None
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
