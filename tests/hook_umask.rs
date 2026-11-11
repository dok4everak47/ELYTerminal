//! The hook's state under a umask that would strip its modes, from a process of its own.

use std::{
    env, fs,
    os::fd::FromRawFd,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};

fn mode(path: &Path) -> u32 {
    fs::metadata(path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        .permissions()
        .mode()
        & 0o777
}

#[test]
fn a_restrictive_umask_leaves_the_state_private_and_usable() {
    let root = env::temp_dir().join(format!("terminai-umask-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let tmp = root.join("tmp");
    fs::create_dir_all(&tmp).expect("a temp folder");
    let tty = root.join("tty");
    fs::write(&tty, "").expect("a tty file");
    let exe = env!("CARGO_BIN_EXE_terminai");
    let run = |event: &str, payload: &str| {
        let mut command = Command::new("/bin/sh");
        command
            .args([
                "-c",
                "umask 0277; printf %s \"$2\" | \"$0\" hook claude \"$1\"",
                exe,
                event,
                payload,
            ])
            .env("TERMINAI_HOOK", "1")
            .env("TERMINAI_TTY", &tty)
            .env("TMPDIR", &tmp)
            .env("HOME", &root);
        // No controlling terminal, so the hook falls back to `TERMINAI_TTY` even when a developer runs the tests from one.
        // SAFETY: setsid runs in the child, before exec.
        unsafe {
            use std::os::unix::process::CommandExt;
            command.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
        let output = command.output().expect("sh runs");
        assert!(
            output.status.success(),
            "{event}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        output.stdout
    };
    let said = run(
        "UserPromptSubmit",
        "{\"session_id\":\"s1\",\"prompt\":\"task\"}",
    );
    // The report goes to the terminal, not stdout, which the agent reads as a hook's decision.
    assert!(said.is_empty(), "the hook prints nothing: {said:?}");
    let said = fs::read_to_string(&tty).expect("the tty file");
    // A writer that holds no terminal's foreground lands its record but stamps no app.
    assert!(
        said.contains("\x1b]7501;state=working:id=claude:app=claude:title="),
        "the record lands: {said:?}"
    );
    assert!(!said.contains("pgrp="), "and names no group: {said:?}");
    let dir: PathBuf = fs::read_dir(&tmp)
        .expect("the temp folder")
        .filter_map(|entry| {
            let entry = entry.ok()?;
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("terminai-hooks-")
                .then(|| entry.path())
        })
        .next()
        .expect("a state folder");
    assert_eq!(mode(&dir), 0o700, "the folder is this user's alone");
    let state = dir.join("claude-7331");
    assert_eq!(mode(&state), 0o600, "the prompt is this user's alone");
    assert!(
        fs::read_to_string(&state)
            .expect("the prompt")
            .starts_with("task")
    );
    run(
        "PreToolUse",
        "{\"session_id\":\"s1\",\"tool_name\":\"Bash\"}",
    );
    let said = fs::read_to_string(&state).expect("the prompt");
    assert!(said.contains("task"), "the title stays: {said}");
    assert!(said.contains("Bash"), "a tool writes: {said}");
    let _ = fs::remove_dir_all(&root);
}

/// A real pty: the job holding its foreground stamps its app, and a background job beside it does not.
#[test]
fn only_the_job_holding_the_terminal_stamps_its_app() {
    let root = env::temp_dir().join(format!("terminai-pty-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("a temp folder");
    let exe = env!("CARGO_BIN_EXE_terminai");
    let hook = format!("echo '{{\"prompt\":\"task\"}}' | '{exe}' hook claude UserPromptSubmit");
    // The shell reads the foreground report, then a background one beside it.
    let script = format!("set -m; {hook}; set +m; {hook} & wait; sleep 0.2");
    // SAFETY: openpty runs here for a pair this test owns; the slave is the child's terminal.
    let mut master = 0;
    let mut slave = 0;
    let made = unsafe {
        libc::openpty(
            &raw mut master,
            &raw mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    assert_eq!(made, 0, "a pty pair");
    let mut command = Command::new("/bin/sh");
    command
        .arg("-c")
        .arg(&script)
        .env("TERMINAI_HOOK", "1")
        .env("TMPDIR", &root)
        .env("HOME", &root)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
    // SAFETY: setsid and the dup2s run in the child, before exec.
    unsafe {
        use std::os::unix::process::CommandExt;
        command.pre_exec(move || {
            libc::setsid();
            if libc::ioctl(slave, libc::TIOCSCTTY.into(), 0) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            if libc::dup2(slave, 0) < 0 || libc::dup2(slave, 1) < 0 || libc::dup2(slave, 2) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut child = command.spawn().expect("the shell starts");
    let mut out = Vec::new();
    use std::io::Read;
    // The master reads what the child and its hooks write to the terminal.
    let mut master = unsafe { std::fs::File::from_raw_fd(master) };
    let reader = std::thread::spawn(move || {
        let mut buffer = [0u8; 8192];
        loop {
            match master.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => out.extend_from_slice(&buffer[..n]),
                Err(_) => break,
            }
        }
        out
    });
    let status = child.wait().expect("the shell ends");
    assert!(status.success(), "the shell ends cleanly");
    let _ = child.stdout.take();
    let out = reader.join().expect("the reader");
    let text = String::from_utf8_lossy(&out);
    let reports: Vec<&str> = text
        .split("\x1b]7501;")
        .skip(1)
        .filter_map(|rest| rest.split("\x1b\\").next())
        .collect();
    assert_eq!(reports.len(), 2, "both reports land: {text:?}");
    assert!(
        reports[0].contains("pgrp="),
        "the job holding the terminal stamps its app: {:?}",
        reports[0]
    );
    assert!(
        !reports[1].contains("pgrp="),
        "the background job beside it stamps nothing: {:?}",
        reports[1]
    );
    let _ = fs::remove_dir_all(&root);
}
