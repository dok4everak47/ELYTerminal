//! Which shell a test starts, and why one may be skipped: the host decides.

/// The path `shell` runs from, which the tests start in a pty of its own.
pub(super) fn installed(shell: &str) -> String {
    let found = std::process::Command::new("/bin/sh")
        .args(["-c", &format!("command -v {shell}")])
        .output()
        .expect("sh runs");
    assert!(found.status.success(), "{shell} is not installed");
    String::from_utf8(found.stdout)
        .expect("utf-8")
        .trim()
        .to_string()
}

/// Whether `shell` has a line editor: a bash built without readline has no `bind`, and prints a prompt's markers as themselves.
fn has_line_editor(shell: &str) -> bool {
    std::process::Command::new(shell)
        .args(["-c", "type -t bind"])
        .output()
        .is_ok_and(|out| String::from_utf8_lossy(&out.stdout).trim() == "builtin")
}

/// The bash to test, preferring one with a line editor: nixpkgs' `bash` is built without readline, `/bin/bash` is not.
pub(super) fn bash() -> Option<String> {
    for shell in [installed("bash"), "/bin/bash".to_string()] {
        if has_line_editor(&shell) {
            return Some(shell);
        }
    }
    eprintln!("term::shell: no bash with a line editor here, so the bash tests are skipped");
    None
}

/// The zsh to test, or none after saying why: a system rc that takes `ZDOTDIR` back leaves the hooks to the user's own `~/.zshrc`.
pub(super) fn zsh() -> Option<String> {
    for path in ["/etc/zshenv", "/etc/zshrc"] {
        let takes = std::fs::read_to_string(path)
            .is_ok_and(|text| text.lines().any(|line| line.contains("ZDOTDIR")));
        if takes {
            eprintln!(
                "term::shell: {path} takes ZDOTDIR back, so the zsh hooks ride ~/.zshrc here: skipped"
            );
            return None;
        }
    }
    Some(installed("zsh"))
}
