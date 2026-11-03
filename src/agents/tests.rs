use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use super::*;

/// An empty folder of its own, for one test.
fn folder(name: &str) -> PathBuf {
    let folder = env::temp_dir().join(format!("terminai-agents-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("a temp folder");
    folder
}

fn group(command: &str) -> Value {
    json!({"hooks": [{"type": "command", "command": command}]})
}

#[test]
fn our_hooks_join_each_event_after_the_ones_already_there() {
    let exe = Path::new("/Applications/TermiNai.app/Contents/MacOS/terminai");
    let theirs = group("atuin hook claude-code");
    let before = json!({"model": "x", "hooks": {"PreToolUse": [{"matcher": "Bash", "hooks": theirs["hooks"].clone()}]}});
    let after = merged(before, exe, Agent::Claude, true).expect("a merge");
    assert_eq!(after["model"], "x", "the rest of the file stays");
    let pre = after["hooks"]["PreToolUse"].as_array().expect("a list");
    assert_eq!(pre.len(), 2, "theirs then ours");
    assert_eq!(pre[0]["hooks"][0]["command"], "atuin hook claude-code");
    assert_eq!(
        pre[1]["hooks"][0]["command"],
        "/Applications/TermiNai.app/Contents/MacOS/terminai hook claude PreToolUse"
    );
    let start = after["hooks"]["SessionStart"].as_array().expect("a list");
    assert_eq!(start.len(), 1);
    assert_eq!(start[0]["hooks"][0]["timeout"], 5);
}

#[test]
fn installing_twice_leaves_one_hook_and_removing_takes_only_ours() {
    let exe = Path::new("/opt/terminai");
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
    let before = json!({"hooks": {"Stop": [group("/old/place/terminai hook claude Stop")]}});
    let after = merged(
        before,
        Path::new("/new/place/terminai"),
        Agent::Claude,
        false,
    )
    .expect("a merge");
    assert_eq!(after, json!({"hooks": {}}), "the event emptied and went");
}

#[test]
fn a_hook_of_the_name_before_the_rename_goes_too() {
    let before = json!({"hooks": {"Stop": [group("/old/place/elyterminal hook claude Stop")]}});
    let after = merged(
        before,
        Path::new("/new/place/terminai"),
        Agent::Claude,
        false,
    )
    .expect("a merge");
    assert_eq!(after, json!({"hooks": {}}), "the old name is ours too");
}

#[test]
fn a_path_with_a_space_goes_in_as_one_word() {
    let exe = Path::new("/Applications/Nix Apps/TermiNai.app/Contents/MacOS/terminai");
    let command = command(exe, "claude", "Stop").expect("a command");
    assert_eq!(
        command,
        "'/Applications/Nix Apps/TermiNai.app/Contents/MacOS/terminai' hook claude Stop"
    );
    assert!(
        names(&json!({"command": command}), "claude"),
        "and still reads as ours"
    );
}

#[test]
fn a_shell_metacharacter_is_quoted_for_the_shell_and_read_back_whole() {
    for path in [
        "/Applications/R&D/terminai",
        "/Users/o'brien/bin/terminai",
        "/opt/a;b/terminai",
        "/opt/$HOME/terminai",
    ] {
        let command = command(Path::new(path), "claude", "Stop").expect("a command");
        assert_eq!(words(&command)[0], path, "{command}");
        assert!(names(&json!({"command": command}), "claude"), "{command}");
    }
}

#[test]
fn a_path_not_in_utf8_is_refused_by_name() {
    use std::os::unix::ffi::OsStrExt;
    let exe = Path::new(OsStr::from_bytes(b"/opt/\xff/terminai"));
    let error = command(exe, "claude", "Stop").expect_err("no command");
    assert!(format!("{error:#}").contains("not UTF-8"), "{error:#}");
}

#[test]
fn a_file_says_whether_its_agent_reports() {
    let folder = folder("survey");
    let file = folder.join("settings.json");
    let exe = Path::new("/opt/terminai");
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
            installed: vec![Agent::Claude],
            failed: Vec::new(),
        }
    );
    assert!(state.reports());
    let root = merged(root, exe, Agent::Claude, false).expect("a merge");
    write(&file, &root).expect("the file");
    assert!(!installed(exe, &file, Agent::Claude).expect("a read"));
}

#[test]
fn an_unreadable_config_is_named_in_the_state() {
    let folder = folder("survey-broken");
    let file = folder.join("settings.json");
    fs::write(&file, "{not json").expect("a file");
    let state = survey(Path::new("/opt/terminai"), &[(Agent::Claude, file)]);
    assert_eq!(state.present, vec![Agent::Claude]);
    assert!(state.installed.is_empty());
    assert_eq!(state.failed.len(), 1);
    assert!(
        state.failed[0].contains("settings.json"),
        "{:?}",
        state.failed
    );
}

#[test]
fn a_partial_install_reads_as_none_and_install_fills_it() {
    let folder = folder("partial");
    let file = folder.join("settings.json");
    let exe = Path::new("/opt/terminai");
    let one = json!({"hooks": {"Stop": [group("/opt/terminai hook claude Stop")]}});
    write(&file, &one).expect("the file");
    assert!(
        !installed(exe, &file, Agent::Claude).expect("a read"),
        "one event of ten is no install"
    );
    let root = merged(one, exe, Agent::Claude, true).expect("a merge");
    write(&file, &root).expect("the file");
    assert!(installed(exe, &file, Agent::Claude).expect("a read"));
}

#[test]
fn an_event_that_reports_another_event_is_no_install() {
    let folder = folder("wrong-event");
    let file = folder.join("settings.json");
    let exe = Path::new("/opt/terminai");
    let mut hooks = serde_json::Map::new();
    for event in Agent::Claude.events() {
        hooks.insert(
            (*event).into(),
            json!([group("/opt/terminai hook claude Stop")]),
        );
    }
    write(&file, &json!({"hooks": hooks})).expect("the file");
    assert!(
        !installed(exe, &file, Agent::Claude).expect("a read"),
        "a Stop command under every event reports no prompt"
    );
}

#[test]
fn an_existing_temp_is_no_way_in() {
    use std::os::unix::fs::symlink;
    let folder = folder("temp-link");
    let file = folder.join("settings.json");
    let victim = folder.join("victim");
    fs::write(&victim, "kept").expect("a file");
    fs::write(&file, "{}").expect("a config");
    // The name an older copy wrote; the write now never opens an existing entry.
    let temp = folder.join(format!(".settings.json.{}.tmp", std::process::id()));
    symlink(&victim, &temp).expect("a link");
    let exe = Path::new("/opt/terminai");
    let root = merged(json!({}), exe, Agent::Claude, true).expect("a merge");
    write(&file, &root).expect("the write");
    assert_eq!(fs::read_to_string(&victim).expect("the victim"), "kept");
    assert!(installed(exe, &file, Agent::Claude).expect("a read"));
}

#[test]
fn a_temp_name_that_is_taken_is_never_followed() {
    use std::os::unix::fs::symlink;
    let folder = folder("pour-link");
    let base = folder.join("settings.json");
    let victim = folder.join("victim");
    fs::write(&victim, "kept").expect("a file");
    // A tag held fixed takes one name; the link at it is never opened.
    let temp = folder.join(".settings.json.tag.tmp");
    symlink(&victim, &temp).expect("a link");
    let error = pour_with(&base, 0o600, |_| "tag".into()).expect_err("a taken name");
    assert!(format!("{error:#}").contains("no temp file"), "{error:#}");
    assert_eq!(fs::read_to_string(&victim).expect("the victim"), "kept");
    let kind = fs::symlink_metadata(&temp).expect("the link").file_type();
    assert!(kind.is_symlink(), "the entry stays what it was");
}

#[test]
fn a_new_temp_is_its_own_and_gets_the_mode_asked_for() {
    use std::os::unix::fs::PermissionsExt;
    let folder = folder("pour");
    let base = folder.join("settings.json");
    let (first, _file) = pour(&base, 0o600).expect("a temp");
    let (second, _file) = pour(&base, 0o600).expect("another");
    assert_ne!(first, second, "each temp is its own name");
    let mode = fs::metadata(&first).expect("the temp").permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "the mode asked for, not the umask's");
    let _ = fs::remove_file(first);
    let _ = fs::remove_file(second);
}

#[test]
fn a_new_config_is_private_and_an_existing_mode_stays() {
    use std::os::unix::fs::PermissionsExt;
    let folder = folder("modes");
    let file = folder.join("settings.json");
    let exe = Path::new("/opt/terminai");
    let root = merged(json!({}), exe, Agent::Claude, true).expect("a merge");
    write(&file, &root).expect("the write");
    let mode =
        |file: &std::path::Path| fs::metadata(file).expect("the file").permissions().mode() & 0o777;
    assert_eq!(mode(&file), 0o600, "a new config is the user's alone");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o640)).expect("a mode");
    write(&file, &root).expect("the write");
    assert_eq!(mode(&file), 0o640, "an existing mode stays");
}

#[test]
fn removing_one_agent_leaves_the_other_agent_hook() {
    let exe = Path::new("/opt/terminai");
    let before = json!({"hooks": {"Stop": [
        group("/opt/terminai hook codex Stop"),
        group("/opt/terminai hook claude Stop"),
    ]}});
    let after = merged(before, exe, Agent::Claude, false).expect("a merge");
    let stop = after["hooks"]["Stop"].as_array().expect("a list");
    assert_eq!(stop.len(), 1);
    assert_eq!(
        stop[0]["hooks"][0]["command"],
        "/opt/terminai hook codex Stop"
    );
}

#[test]
fn a_settings_file_that_is_no_json_is_refused_by_name() {
    let folder = folder("broken");
    let file = folder.join("settings.json");
    fs::write(&file, "{not json").expect("a file");
    let error = installed(Path::new("/opt/terminai"), &file, Agent::Claude).expect_err("no read");
    assert!(format!("{error:#}").contains("settings.json"), "{error:#}");
}

#[test]
fn hermes_plugin_names_this_copy_and_only_this_copy() {
    let home = folder("hermes");
    let plugin = hermes::folder(&home);
    let exe = Path::new("/Applications/Nix Apps/TermiNai.app/Contents/MacOS/terminai");
    assert!(
        !hermes::current(exe, &home).expect("a read"),
        "no plugin reads as none"
    );
    let text = hermes::text(exe).expect("a plugin");
    assert!(
        text.contains("HOOK = \"/Applications/Nix Apps/TermiNai.app/Contents/MacOS/terminai\""),
        "{text}"
    );
    hermes::write(exe, &plugin).expect("the plugin");
    assert!(
        !hermes::current(exe, &home).expect("a read"),
        "written but not enabled yet"
    );
    fs::write(
        home.join("config.yaml"),
        "# hand-written\nplugins:\n  enabled:\n    - coucou\n    - terminai-agent-status\n  disabled: []\n",
    )
    .expect("a config");
    assert!(hermes::current(exe, &home).expect("a read"));
    assert!(!hermes::current(Path::new("/old/place/terminai"), &home).expect("a read"));
    fs::remove_file(plugin.join("plugin.yaml")).expect("the manifest goes");
    assert!(
        !hermes::current(exe, &home).expect("a read"),
        "both files are the plugin"
    );
}

#[test]
fn a_plugin_hermes_disabled_is_not_installed() {
    let home = folder("hermes-disabled");
    let plugin = hermes::folder(&home);
    let exe = Path::new("/opt/terminai");
    hermes::write(exe, &plugin).expect("the plugin");
    let config = home.join("config.yaml");
    fs::write(
        &config,
        "plugins:\n  enabled:\n    - terminai-agent-status\n",
    )
    .expect("a config");
    assert!(hermes::current(exe, &home).expect("a read"));
    fs::write(
        &config,
        "plugins:\n  enabled:\n    - terminai-agent-status\n  disabled:\n    - terminai-agent-status\n",
    )
    .expect("a config");
    assert!(
        !hermes::current(exe, &home).expect("a read"),
        "disabled wins"
    );
    fs::write(
        &config,
        "plugins:\n  enabled:\n    - \"terminai-agent-status\"\n  disabled:\n    - \"terminai-agent-status\"\n",
    )
    .expect("a config");
    assert!(
        !hermes::current(exe, &home).expect("a read"),
        "a quoted name counts alike"
    );
    fs::write(
        &config,
        "plugins:\n  enabled:\n    - 'terminai-agent-status'\n",
    )
    .expect("a config");
    assert!(
        hermes::current(exe, &home).expect("a read"),
        "a quoted enabled name counts"
    );
    fs::write(&config, "plugins:\n  enabled: [coucou]\n").expect("a config");
    let error = hermes::current(exe, &home).expect_err("a flow list is no block list");
    assert!(format!("{error:#}").contains("config.yaml"), "{error:#}");
    fs::write(&config, "plugins: {enabled: [terminai-agent-status]}\n").expect("a config");
    let error = hermes::current(exe, &home).expect_err("a flow mapping is no block");
    assert!(format!("{error:#}").contains("no block"), "{error:#}");
}

/// A fake Hermes of `script`, executable, in a folder of its own.
fn fake_hermes(name: &str, script: &str) -> PathBuf {
    let folder = folder(name);
    let fake = folder.join("hermes");
    fs::write(&fake, script).expect("a fake");
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).expect("an executable");
    fake
}

#[test]
fn a_hermes_whose_child_holds_its_output_does_not_hold_the_button() {
    let fake = fake_hermes("hermes-hold", "#!/bin/sh\n(sleep 10) &\nexit 0\n");
    let started = Instant::now();
    hermes::run(
        &fake,
        true,
        fake.parent().expect("a home"),
        Duration::from_secs(10),
        hermes::NAME,
    )
    .expect("a run");
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "the descendant holds a file, not a pipe"
    );
}

#[test]
fn a_hermes_that_will_not_finish_is_named_stuck() {
    let fake = fake_hermes("hermes-stuck", "#!/bin/sh\nsleep 10\n");
    let error = hermes::run(
        &fake,
        true,
        fake.parent().expect("a home"),
        Duration::from_millis(100),
        hermes::NAME,
    )
    .expect_err("a stuck hermes");
    assert!(format!("{error:#}").contains("took over"), "{error:#}");
}

#[test]
fn a_cleanup_that_cannot_names_its_failure_beside_the_first() {
    let home = folder("hermes-leaving");
    let plugin = home.join("plugins");
    fs::create_dir_all(&plugin).expect("a plugin folder");
    fs::set_permissions(&home, fs::Permissions::from_mode(0o555)).expect("a locked parent");
    let error = hermes::leaving(anyhow::anyhow!("agents: the enable failed"), &plugin);
    fs::set_permissions(&home, fs::Permissions::from_mode(0o755)).expect("an unlocked parent");
    let said = format!("{error:#}");
    assert!(said.contains("cannot remove"), "{said}");
    assert!(said.contains("the enable failed"), "{said}");
}

#[test]
fn a_hook_under_an_event_this_release_forgot_goes_too() {
    let before = json!({"hooks": {
        "SubagentStop": [group("/old/terminai hook claude SubagentStop")],
        "Stop": [group("theirs")]
    }});
    let after = merged(before, Path::new("/new/terminai"), Agent::Claude, false).expect("a merge");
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
    let exe = Path::new("/opt/terminai");
    let root = merged(json!({}), exe, Agent::Claude, true).expect("a merge");
    write(&link, &root).expect("the write");
    let kind = fs::symlink_metadata(&link).expect("the link").file_type();
    assert!(kind.is_symlink(), "the link stays a link");
    let text = fs::read_to_string(&kept).expect("the target");
    assert!(text.contains("hook claude"), "{text}");
}

#[test]
fn codex_gets_the_timeout_it_takes_and_claude_the_one_it_had() {
    let root = merged(json!({}), Path::new("/opt/terminai"), Agent::Codex, true).expect("a merge");
    let of = |event: &str| {
        root["hooks"][event][0]["hooks"][0]["timeout"]
            .as_u64()
            .expect("a timeout")
    };
    assert_eq!(of("SessionEnd"), 3, "codex clamps SessionEnd to three");
    assert_eq!(of("Interrupt"), 3, "codex clamps Interrupt to three");
    assert_eq!(of("SessionStart"), 5, "codex keeps five elsewhere");
    assert_eq!(of("PreToolUse"), 5, "codex keeps five elsewhere");

    let claude =
        merged(json!({}), Path::new("/opt/terminai"), Agent::Claude, true).expect("a merge");
    assert_eq!(
        claude["hooks"]["SessionEnd"][0]["hooks"][0]["timeout"], 5,
        "claude has no such clamp"
    );
}
