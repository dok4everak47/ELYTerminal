use std::{env, fs, path::PathBuf};

use serde_json::{Value, json};

use super::*;

/// An empty folder of its own, for one test.
fn folder(name: &str) -> PathBuf {
    let folder = env::temp_dir().join(format!("elyterminal-agents-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("a temp folder");
    folder
}

fn group(command: &str) -> Value {
    json!({"hooks": [{"type": "command", "command": command}]})
}

#[test]
fn our_hooks_join_each_event_after_the_ones_already_there() {
    let exe = Path::new("/Applications/ELYTerminal.app/Contents/MacOS/elyterminal");
    let theirs = group("atuin hook claude-code");
    let before = json!({"model": "x", "hooks": {"PreToolUse": [{"matcher": "Bash", "hooks": theirs["hooks"].clone()}]}});
    let after = merged(before, exe, Agent::Claude, true).expect("a merge");
    assert_eq!(after["model"], "x", "the rest of the file stays");
    let pre = after["hooks"]["PreToolUse"].as_array().expect("a list");
    assert_eq!(pre.len(), 2, "theirs then ours");
    assert_eq!(pre[0]["hooks"][0]["command"], "atuin hook claude-code");
    assert_eq!(
        pre[1]["hooks"][0]["command"],
        "/Applications/ELYTerminal.app/Contents/MacOS/elyterminal hook claude PreToolUse"
    );
    let start = after["hooks"]["SessionStart"].as_array().expect("a list");
    assert_eq!(start.len(), 1);
    assert_eq!(start[0]["hooks"][0]["timeout"], 5);
}

#[test]
fn installing_twice_leaves_one_hook_and_removing_takes_only_ours() {
    let exe = Path::new("/opt/elyterminal");
    let theirs = json!({"hooks": [{"type": "command", "command": "nb-hook"}]});
    let before = json!({"hooks": {"PreToolUse": [theirs]}});
    let once = merged(before, exe, Agent::Codex, true).expect("a merge");
    let twice = merged(once.clone(), exe, Agent::Codex, true).expect("a merge");
    assert_eq!(twice, once, "one hook, not two");
    let after = merged(twice, exe, Agent::Codex, false).expect("a merge");
    assert_eq!(after, json!({"hooks": {"PreToolUse": [theirs]}}));
}

#[test]
fn a_hook_of_another_copy_goes_too() {
    let before = json!({"hooks": {"Stop": [group("/old/place/elyterminal hook claude Stop")]}});
    let after = merged(
        before,
        Path::new("/new/place/elyterminal"),
        Agent::Claude,
        false,
    )
    .expect("a merge");
    assert_eq!(after, json!({"hooks": {}}), "the event emptied and went");
}

#[test]
fn a_path_with_a_space_goes_in_as_one_word() {
    let exe = Path::new("/Applications/Nix Apps/ELYTerminal.app/Contents/MacOS/elyterminal");
    let command = command(exe, "claude", "Stop").expect("a command");
    assert_eq!(
        command,
        "'/Applications/Nix Apps/ELYTerminal.app/Contents/MacOS/elyterminal' hook claude Stop"
    );
    assert!(
        names(&json!({"command": command}), "claude"),
        "and still reads as ours"
    );
}

#[test]
fn a_shell_metacharacter_is_quoted_for_the_shell_and_read_back_whole() {
    for path in [
        "/Applications/R&D/elyterminal",
        "/Users/o'brien/bin/elyterminal",
        "/opt/a;b/elyterminal",
        "/opt/$HOME/elyterminal",
    ] {
        let command = command(Path::new(path), "claude", "Stop").expect("a command");
        assert_eq!(words(&command)[0], path, "{command}");
        assert!(names(&json!({"command": command}), "claude"), "{command}");
    }
}

#[test]
fn a_path_not_in_utf8_is_refused_by_name() {
    use std::os::unix::ffi::OsStrExt;
    let exe = Path::new(OsStr::from_bytes(b"/opt/\xff/elyterminal"));
    let error = command(exe, "claude", "Stop").expect_err("no command");
    assert!(format!("{error:#}").contains("not UTF-8"), "{error:#}");
}

#[test]
fn a_file_says_whether_its_agent_reports() {
    let folder = folder("survey");
    let file = folder.join("settings.json");
    let exe = Path::new("/opt/elyterminal");
    assert!(!installed(exe, &file, Agent::Claude).expect("no file reads as none"));
    let root = merged(json!({}), exe, Agent::Claude, true).expect("a merge");
    write(&file, &root).expect("the file");
    assert!(installed(exe, &file, Agent::Claude).expect("a read"));
    assert!(!installed(exe, &file, Agent::Codex).expect("a read"));
    let state = survey(exe, &[(Agent::Claude, file.clone())]);
    assert_eq!(
        state,
        State {
            present: vec![Agent::Claude],
            installed: vec![Agent::Claude]
        }
    );
    assert!(state.reports());
    let root = merged(root, exe, Agent::Claude, false).expect("a merge");
    write(&file, &root).expect("the file");
    assert!(!installed(exe, &file, Agent::Claude).expect("a read"));
}

#[test]
fn a_settings_file_that_is_no_json_is_refused_by_name() {
    let folder = folder("broken");
    let file = folder.join("settings.json");
    fs::write(&file, "{not json").expect("a file");
    let error =
        installed(Path::new("/opt/elyterminal"), &file, Agent::Claude).expect_err("no read");
    assert!(format!("{error:#}").contains("settings.json"), "{error:#}");
}

#[test]
fn hermes_plugin_names_this_copy_and_only_this_copy() {
    let folder = folder("hermes");
    let file = folder.join("__init__.py");
    let exe = Path::new("/Applications/Nix Apps/ELYTerminal.app/Contents/MacOS/elyterminal");
    assert!(!hermes::current(exe, &file), "no plugin reads as none");
    let text = hermes::text(exe).expect("a plugin");
    assert!(
        text.contains(
            "HOOK = \"/Applications/Nix Apps/ELYTerminal.app/Contents/MacOS/elyterminal\""
        ),
        "{text}"
    );
    hermes::write(exe, &folder).expect("the plugin");
    assert!(hermes::current(exe, &file));
    assert!(!hermes::current(Path::new("/old/place/elyterminal"), &file));
    fs::remove_file(folder.join("plugin.yaml")).expect("the manifest goes");
    assert!(!hermes::current(exe, &file), "both files are the plugin");
}

#[test]
fn a_hook_under_an_event_this_release_forgot_goes_too() {
    let before = json!({"hooks": {
        "SubagentStop": [group("/old/elyterminal hook claude SubagentStop")],
        "Stop": [group("theirs")]
    }});
    let after =
        merged(before, Path::new("/new/elyterminal"), Agent::Claude, false).expect("a merge");
    assert_eq!(after, json!({"hooks": {"Stop": [group("theirs")]}}));
}

#[test]
fn a_symlinked_config_stays_a_link() {
    use std::os::unix::fs::symlink;
    let folder = folder("symlink");
    let kept = folder.join("dotfiles.json");
    let link = folder.join("settings.json");
    fs::write(&kept, "{}").expect("a file");
    symlink(&kept, &link).expect("a link");
    let exe = Path::new("/opt/elyterminal");
    let root = merged(json!({}), exe, Agent::Claude, true).expect("a merge");
    write(&link, &root).expect("the write");
    let kind = fs::symlink_metadata(&link).expect("the link").file_type();
    assert!(kind.is_symlink(), "the link stays a link");
    let text = fs::read_to_string(&kept).expect("the target");
    assert!(text.contains("hook claude"), "{text}");
}
