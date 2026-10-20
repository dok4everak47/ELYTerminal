//! The hook's state under a umask that would strip its modes, from a process of its own.

use std::{
    env, fs,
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
    let root = env::temp_dir().join(format!("elyterminal-umask-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let tmp = root.join("tmp");
    fs::create_dir_all(&tmp).expect("a temp folder");
    let tty = root.join("tty");
    fs::write(&tty, "").expect("a tty file");
    let exe = env!("CARGO_BIN_EXE_elyterminal");
    let run = |event: &str, payload: &str| {
        let output = Command::new("/bin/sh")
            .args([
                "-c",
                "umask 0277; printf %s \"$2\" | \"$0\" hook claude \"$1\"",
                exe,
                event,
                payload,
            ])
            .env("ELYT_HOOK", "1")
            .env("ELYT_TTY", &tty)
            .env("TMPDIR", &tmp)
            .env("HOME", &root)
            .output()
            .expect("sh runs");
        assert!(
            output.status.success(),
            "{event}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    run(
        "UserPromptSubmit",
        "{\"session_id\":\"s1\",\"prompt\":\"task\"}",
    );
    let dir: PathBuf = fs::read_dir(&tmp)
        .expect("the temp folder")
        .filter_map(|entry| {
            let entry = entry.ok()?;
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("elyterminal-hooks-")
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
