//! Hermes' plugin through its own CLI, a fake that records what it was handed.

use std::{env, fs, os::unix::fs::PermissionsExt};

use elyterminal::agents::{self, Agent};

/// The fake Hermes: logs its words and the home, removes the plugin as `plugins remove` does.
const FAKE: &str = r#"#!/bin/sh
echo "$@" >> "$FAKE_LOG"
echo "HERMES_HOME=$HERMES_HOME" >> "$FAKE_LOG"
if [ "$1 $2" = "plugins remove" ]; then
  rm -rf "$HERMES_HOME/plugins/elyterminal-agent-status"
fi
exit "${FAKE_EXIT:-0}"
"#;

#[test]
fn the_plugin_is_written_enabled_and_removed_through_hermes() {
    let home = env::temp_dir().join(format!("elyterminal-hermes-e2e-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    let hermes_home = home.join("hermes");
    let bin = home.join("bin");
    fs::create_dir_all(hermes_home.join("plugins")).expect("a Hermes home");
    fs::create_dir_all(&bin).expect("a bin folder");
    let log = home.join("log");
    let fake = bin.join("hermes");
    fs::write(&fake, FAKE).expect("a fake hermes");
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).expect("an executable");
    // SAFETY: this test binary has its environment to itself; Claude's and Codex's homes stay absent.
    unsafe {
        env::set_var("HERMES_HOME", &hermes_home);
        env::set_var("CLAUDE_CONFIG_DIR", home.join("claude"));
        env::set_var("CODEX_HOME", home.join("codex"));
        env::set_var("FAKE_LOG", &log);
        env::set_var("PATH", format!("{}:/usr/bin:/bin", bin.display()));
    }

    let state = agents::state();
    assert_eq!(state.present, vec![Agent::Hermes]);
    assert!(!state.reports(), "{state:?}");

    // Hermes' current check reads this program's own path, which state() takes as current_exe's.
    let exe = env::current_exe().expect("the test binary's path");
    let exe = exe.as_path();
    for (agent, done) in agents::apply(exe, &state, true) {
        done.unwrap_or_else(|error| panic!("{}: {error:#}", agent.name()));
    }
    assert!(agents::state().reports());
    let said = fs::read_to_string(&log).expect("the fake's log");
    assert!(
        said.contains("plugins enable elyterminal-agent-status --no-allow-tool-override"),
        "{said}"
    );
    assert!(
        said.contains(&format!("HERMES_HOME={}", hermes_home.display())),
        "{said}"
    );

    let state = agents::state();
    for (agent, done) in agents::apply(exe, &state, false) {
        done.unwrap_or_else(|error| panic!("{}: {error:#}", agent.name()));
    }
    assert_eq!(agents::state().installed, Vec::new());
    let said = fs::read_to_string(&log).expect("the fake's log");
    assert!(
        said.contains("plugins remove elyterminal-agent-status"),
        "{said}"
    );
    let folder = agents::hermes::folder(&hermes_home);
    assert!(!folder.exists(), "Hermes took it out");

    // A failing CLI leaves no plugin behind.
    unsafe { env::set_var("FAKE_EXIT", "1") };
    let state = agents::state();
    let done = agents::apply(exe, &state, true);
    assert_eq!(done.len(), 1);
    assert!(done[0].1.is_err(), "the failure comes back");
    assert!(!folder.exists(), "no half-installed plugin");
}
