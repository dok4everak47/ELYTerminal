//! The `hook` mode: an agent reports what it is doing to its terminal, OSC 7501.

use std::{
    env,
    ffi::OsStr,
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    path::PathBuf,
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
    let Some(reading) = reading(&event, &payload) else {
        return Some(0);
    };
    let Some(mut tty) = tty() else {
        eprintln!("elyterminal hook: no terminal to report to");
        return Some(0);
    };
    if let Err(error) = tty.write_all(sequence(&agent, &reading).as_bytes()) {
        eprintln!("elyterminal hook: cannot write the report: {error}");
    }
    Some(0)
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
        let shown = String::from_utf8_lossy(&output.stdout);
        let mut fields = shown.split_whitespace();
        let (Some(parent), Some(name)) = (fields.next(), fields.next()) else {
            break;
        };
        if name != "??" && name != "?" {
            let path = PathBuf::from(format!("/dev/{name}"));
            if let Ok(file) = OpenOptions::new().write(true).open(path) {
                return Some(file);
            }
        }
        pid = parent.parse().ok()?;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn said(event: &str, payload: Value) -> Option<Record> {
        reading(event, &payload)
    }

    #[test]
    fn a_prompt_is_the_task_and_a_tool_is_the_last_action() {
        let prompt = said(
            "UserPromptSubmit",
            json!({"prompt": "fix the failing auth test"}),
        );
        assert_eq!(
            prompt,
            Some(Record::state("working").title(Some("fix the failing auth test".into())))
        );
        let call = said(
            "PreToolUse",
            json!({"tool_name": "Bash", "tool_input": {"command": "cargo test auth"}}),
        );
        assert_eq!(
            call,
            Some(Record::state("working").msg(Some("Bash: cargo test auth".into())))
        );
        assert_eq!(
            said("PostToolUse", json!({"tool_name": "Read"})),
            Some(Record::state("working").msg(Some("Read".into())))
        );
    }

    #[test]
    fn a_permission_waits_and_a_stop_is_done() {
        assert_eq!(
            said(
                "Notification",
                json!({"notification_type": "permission_prompt", "message": "Claude needs your permission to use Bash"})
            ),
            Some(
                Record::state("blocked")
                    .kind("permission")
                    .title(Some("Claude needs your permission to use Bash".into()))
            )
        );
        assert_eq!(
            said(
                "PermissionRequest",
                json!({"tool_name": "Bash", "tool_input": {"command": "rm -rf build"}})
            ),
            Some(
                Record::state("blocked")
                    .kind("permission")
                    .msg(Some("Bash: rm -rf build".into()))
            )
        );
        assert_eq!(
            said(
                "Notification",
                json!({"notification_type": "elicitation_dialog"})
            ),
            Some(Record::state("blocked").kind("question"))
        );
        assert_eq!(said("Stop", json!({})), Some(Record::state("done")));
        assert_eq!(said("StopFailure", json!({})), Some(Record::state("error")));
        assert_eq!(said("SessionEnd", json!({})), Some(Record::state("clear")));
        assert_eq!(said("SubagentStop", json!({})), None);
        assert_eq!(
            said("Notification", json!({"notification_type": "auth_success"})),
            None
        );
    }

    #[test]
    fn a_record_is_one_osc_7501_body() {
        let blocked = sequence(
            "claude",
            &Record::state("blocked")
                .kind("permission")
                .title(Some("Fix auth".into()))
                .msg(Some("Bash: ls".into())),
        );
        assert_eq!(
            blocked,
            "\x1b]7501;state=blocked:kind=permission:id=claude:app=claude:title=Rml4IGF1dGg=:msg=QmFzaDogbHM=\x1b\\"
        );
        assert_eq!(
            sequence("codex", &Record::state("clear")),
            "\x1b]7501;state=clear:id=codex:app=codex\x1b\\"
        );
    }

    #[test]
    fn the_terminal_reads_the_record_as_its_own() {
        use crate::term::status::{self, Kind, State, Status};
        let record = Record::state("blocked")
            .kind("permission")
            .title(Some("Fix auth".into()))
            .msg(Some("Bash: ls".into()));
        let sequence = sequence("claude", &record);
        let body = sequence
            .strip_prefix("\x1b]7501;")
            .and_then(|rest| rest.strip_suffix("\x1b\\"))
            .expect("one OSC 7501 sequence");
        let read = status::read(body.as_bytes(), sequence.len()).expect("the terminal takes it");
        let Status::Report(id, said) = read else {
            panic!("no report but {read:?}");
        };
        assert_eq!(id, "claude");
        assert_eq!(said.state, State::Blocked);
        assert_eq!(said.kind, Some(Kind::Permission));
        assert_eq!(said.app.as_deref(), Some("claude"));
        assert_eq!(said.title.as_deref(), Some("Fix auth"));
        assert_eq!(said.msg.as_deref(), Some("Bash: ls"));
    }

    #[test]
    fn a_long_tool_name_is_cut_before_the_terminal_drops_it() {
        let name = format!("\u{1b}{}", "x".repeat(5000));
        let record = said(
            "PreToolUse",
            json!({"tool_name": name, "tool_input": {"command": "y".repeat(5000)}}),
        )
        .expect("a record");
        let msg = record.msg.clone().expect("a message");
        assert!(msg.len() <= 120, "{} bytes", msg.len());
        assert!(!msg.chars().any(char::is_control), "{msg}");
        let sequence = sequence("claude", &record);
        let body = sequence
            .strip_prefix("\x1b]7501;")
            .and_then(|rest| rest.strip_suffix("\x1b\\"))
            .expect("one OSC 7501 sequence");
        assert!(
            crate::term::status::read(body.as_bytes(), sequence.len()).is_some(),
            "the terminal takes it"
        );
        let failed =
            said("PostToolUseFailure", json!({"tool_name": "z".repeat(5000)})).expect("a record");
        assert!(
            failed.msg.expect("a message").len() <= 120,
            "the suffix fits too"
        );
    }

    #[test]
    fn a_text_goes_on_one_line_and_is_cut_on_a_character_edge() {
        assert_eq!(clip("a\nb\tc  d", 100), "a b c d");
        assert_eq!(clip("héllo", 2), "h");
        assert_eq!(clip("ééé", 4), "éé");
    }
}
