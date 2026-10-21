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
                .msg(Some("Claude needs your permission to use Bash".into()))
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
        Some(unsafe { libc::getpgrp() }),
    );
    assert_eq!(
        blocked,
        format!(
            "\x1b]7501;state=blocked:kind=permission:id=claude:app=claude:pgrp={}:title=Rml4IGF1dGg=:msg=QmFzaDogbHM=\x1b\\",
            unsafe { libc::getpgrp() }
        )
    );
    assert_eq!(
        sequence(
            "codex",
            &Record::state("clear"),
            Some(unsafe { libc::getpgrp() })
        ),
        format!(
            "\x1b]7501;state=clear:id=codex:app=codex:pgrp={}\x1b\\",
            unsafe { libc::getpgrp() }
        )
    );
}

/// One record as the terminal reads it, through the OSC 7501 parser both sides share.
fn through(record: &Record) -> crate::term::status::Status {
    use crate::term::status;
    let sequence = sequence("claude", record, Some(unsafe { libc::getpgrp() }));
    let body = sequence
        .strip_prefix("\x1b]7501;")
        .and_then(|rest| rest.strip_suffix("\x1b\\"))
        .expect("one OSC 7501 sequence");
    status::read(body.as_bytes(), sequence.len()).expect("the terminal takes it")
}

#[test]
fn every_record_the_hook_writes_is_one_the_terminal_reads() {
    use crate::term::status::{Kind, State, Status};
    let cases: [(&str, Value, State, Option<Kind>); 12] = [
        ("SessionStart", json!({}), State::Idle, None),
        (
            "UserPromptSubmit",
            json!({"prompt": "fix auth"}),
            State::Working,
            None,
        ),
        (
            "PreToolUse",
            json!({"tool_name": "Bash", "tool_input": {"command": "ls"}}),
            State::Working,
            None,
        ),
        (
            "PostToolUse",
            json!({"tool_name": "Read"}),
            State::Working,
            None,
        ),
        (
            "PostToolUseFailure",
            json!({"tool_name": "Read"}),
            State::Working,
            None,
        ),
        (
            "PermissionRequest",
            json!({"tool_name": "Bash"}),
            State::Blocked,
            Some(Kind::Permission),
        ),
        (
            "Notification",
            json!({"notification_type": "permission_prompt"}),
            State::Blocked,
            Some(Kind::Permission),
        ),
        (
            "Notification",
            json!({"notification_type": "elicitation_dialog"}),
            State::Blocked,
            Some(Kind::Question),
        ),
        (
            "Notification",
            json!({"notification_type": "idle_prompt"}),
            State::Done,
            None,
        ),
        ("Stop", json!({}), State::Done, None),
        ("Interrupt", json!({}), State::Done, None),
        ("StopFailure", json!({}), State::Error, None),
    ];
    for (event, payload, state, kind) in cases {
        let record = reading(event, &payload).unwrap_or_else(|| panic!("{event} says nothing"));
        let Status::Report(id, read) = through(&record) else {
            panic!("{event} is no report");
        };
        assert_eq!(id, "claude", "{event}");
        assert_eq!(read.state, state, "{event}");
        assert_eq!(read.kind, kind, "{event}");
        assert_eq!(read.app.as_deref(), Some("claude"), "{event}");
    }
    let clear = reading("SessionEnd", &json!({})).expect("a record");
    // A clear carries the writer's group, so the terminal can refuse one that names its session's own.
    assert_eq!(
        through(&clear),
        Status::Clear(Some("claude".into()), Some(unsafe { libc::getpgrp() }))
    );
}

#[test]
fn the_terminal_reads_the_record_as_its_own() {
    use crate::term::status::{Kind, State, Status};
    let record = Record::state("blocked")
        .kind("permission")
        .title(Some("Fix auth".into()))
        .msg(Some("Bash: ls".into()));
    let Status::Report(id, said) = through(&record) else {
        panic!("no report");
    };
    assert_eq!(id, "claude");
    assert_eq!(said.state, State::Blocked);
    assert_eq!(said.kind, Some(Kind::Permission));
    assert_eq!(said.app.as_deref(), Some("claude"));
    assert_eq!(said.title.as_deref(), Some("Fix auth"));
    assert_eq!(said.msg.as_deref(), Some("Bash: ls"));
}

#[test]
fn a_prompt_waits_for_the_tools_that_follow_it() {
    let payload = json!({"session_id": format!("elyterminal-hook-test-{}", std::process::id())});
    let event = |event: &str, said: Value| {
        let mut record = reading(event, &said).expect("a record");
        keep("claude", event, &payload, &mut record);
        record
    };
    event("UserPromptSubmit", json!({"prompt": "fix auth"}));
    let call = event("PreToolUse", json!({"tool_name": "Bash"}));
    assert_eq!(call.title.as_deref(), Some("fix auth"), "the task stays");
    let blocked = event(
        "Notification",
        json!({"notification_type": "permission_prompt", "message": "Claude needs permission"}),
    );
    assert_eq!(
        blocked.title.as_deref(),
        Some("fix auth"),
        "a permission is no task"
    );
    assert_eq!(blocked.msg.as_deref(), Some("Claude needs permission"));
    let stop = event("Stop", json!({}));
    assert_eq!(stop.title.as_deref(), Some("fix auth"));
    assert_eq!(
        stop.msg.as_deref(),
        Some("Claude needs permission"),
        "and the last action with it"
    );
    event("SessionEnd", json!({}));
    let later = event("PreToolUse", json!({"tool_name": "Read"}));
    assert_eq!(later.title, None, "a new session starts clean");
}

#[test]
fn a_prompt_is_kept_in_a_private_folder_and_a_link_is_not_followed() {
    use std::{os::unix::fs::PermissionsExt, os::unix::fs::symlink};
    let payload = json!({"session_id": format!("elyterminal-hook-privacy-{}", std::process::id())});
    let mut record = Record::state("working").title(Some("the task".into()));
    keep("claude", "UserPromptSubmit", &payload, &mut record);
    let file = state_file("claude", &payload).expect("a file");
    let dir = file.parent().expect("a folder").to_path_buf();
    let mode =
        |path: &std::path::Path| fs::metadata(path).expect("a file").permissions().mode() & 0o777;
    assert_eq!(mode(&dir), 0o700, "the folder is this user's alone");
    assert_eq!(mode(&file), 0o600, "and so is the prompt");
    let victim = dir.join("victim");
    fs::write(&victim, "kept").expect("a file");
    fs::remove_file(&file).expect("the prompt goes");
    symlink(&victim, &file).expect("a link");
    let mut record = Record::state("working").title(Some("planted".into()));
    keep("claude", "UserPromptSubmit", &payload, &mut record);
    assert_eq!(fs::read_to_string(&victim).expect("the victim"), "kept");
    let kind = fs::symlink_metadata(&file).expect("the prompt").file_type();
    assert!(!kind.is_symlink(), "the link is replaced, not followed");
    let _ = fs::remove_file(&file);
    let _ = fs::remove_file(file.with_extension("lock"));
    let _ = fs::remove_file(&victim);
}

#[test]
fn session_ids_that_would_flatten_alike_stay_apart() {
    let a = state_file("claude", &json!({"session_id": "session:1"})).expect("a file");
    let b = state_file("claude", &json!({"session_id": "session_1"})).expect("a file");
    assert_ne!(a, b, "the id is encoded, not flattened");
}

#[test]
fn a_prompt_survives_parallel_tools() {
    let payload =
        json!({"session_id": format!("elyterminal-hook-parallel-{}", std::process::id())});
    let mut record = Record::state("working").title(Some("the task".into()));
    keep("claude", "UserPromptSubmit", &payload, &mut record);
    std::thread::scope(|scope| {
        for _ in 0..16 {
            let payload = payload.clone();
            scope.spawn(move || {
                let mut record = Record::state("working").msg(Some("Bash".into()));
                keep("claude", "PreToolUse", &payload, &mut record);
            });
        }
    });
    let mut stop = Record::state("done");
    keep("claude", "Stop", &payload, &mut stop);
    assert_eq!(stop.title.as_deref(), Some("the task"));
    assert_eq!(stop.msg.as_deref(), Some("Bash"));
    let file = state_file("claude", &payload).expect("a file");
    let _ = fs::remove_file(&file);
    let _ = fs::remove_file(file.with_extension("lock"));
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
    through(&record);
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

#[test]
fn ps_names_a_parent_and_its_terminal() {
    assert_eq!(shown(b"  1 ttys001\n"), Some((1, Some("ttys001".into()))));
    assert_eq!(shown(b"  1 ??\n"), Some((1, None)));
    assert_eq!(shown(b"42 ?"), Some((42, None)));
    assert_eq!(shown(b"garbage"), None);
    assert_eq!(shown(b""), None);
}

#[test]
fn a_fifo_with_no_reader_never_holds_the_report() {
    let dir = std::env::temp_dir().join(format!("elyterminal-tty-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a temp folder");
    let fifo = dir.join("tty");
    let made = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("mkfifo runs");
    assert!(made.success(), "mkfifo makes the fifo");
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(terminal(&fifo).is_ok());
    });
    match receiver.recv_timeout(std::time::Duration::from_secs(2)) {
        Ok(opened) => assert!(!opened, "a fifo with no reader opened"),
        Err(_) => panic!("the open waited for a writer"),
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_report_names_the_group_that_wrote_it() {
    use crate::term::status::Status;
    let Status::Report(_, read) = through(&Record::state("working").msg(Some("Bash: ls".into())))
    else {
        panic!("a report");
    };
    // SAFETY: getpgrp reads the caller's own process group.
    let group = unsafe { libc::getpgrp() };
    assert_eq!(
        read.pgrp,
        Some(group),
        "the hook's own group, not the pty's"
    );
}

/// A report from a writer that leads nothing carries no group, so no row marks its app.
#[test]
fn a_report_from_no_leading_job_names_no_group() {
    use crate::term::status::Status;
    let body = sequence("claude", &Record::state("working"), None);
    let body = body
        .strip_prefix("\x1b]7501;")
        .and_then(|rest| rest.strip_suffix("\x1b\\"))
        .expect("one sequence");
    let Status::Report(_, read) =
        crate::term::status::read(body.as_bytes(), body.len()).expect("the terminal takes it")
    else {
        panic!("a report");
    };
    assert_eq!(read.app.as_deref(), Some("claude"), "the app still lands");
    assert_eq!(read.pgrp, None, "but nothing bounds it");
}
