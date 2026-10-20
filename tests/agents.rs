//! The agent hooks, through each agent's own config folder.

use std::{env, fs, path::Path};

use elyterminal::agents::{self, Agent};

/// This test binary has its environment to itself, so the folders can be its own.
#[test]
fn the_hooks_go_into_the_agents_this_machine_has_and_come_out_again() {
    let home = env::temp_dir().join(format!("elyterminal-agents-e2e-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    for folder in ["claude", "codex"] {
        fs::create_dir_all(home.join(folder)).expect("a config folder");
    }
    let claude = home.join("claude/settings.json");
    fs::write(&claude, r#"{"model": "x", "hooks": {}}"#).expect("a settings file");
    // SAFETY: no other test in this binary reads or writes these; Hermes' home stays absent.
    unsafe {
        env::set_var("CLAUDE_CONFIG_DIR", home.join("claude"));
        env::set_var("CODEX_HOME", home.join("codex"));
        env::set_var("HERMES_HOME", home.join("hermes"));
    }

    let state = agents::state();
    assert_eq!(state.present, vec![Agent::Claude, Agent::Codex]);
    assert!(!state.reports());

    let exe = Path::new("/Applications/ELYTerminal.app/Contents/MacOS/elyterminal");
    for (agent, done) in agents::apply(exe, &state, true) {
        done.unwrap_or_else(|error| panic!("{}: {error:#}", agent.name()));
    }
    let state = agents::state();
    assert!(state.reports(), "{state:?}");
    let settings: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&claude).expect("a read")).expect("JSON");
    assert_eq!(settings["model"], "x", "the rest of the file stays");
    assert_eq!(
        settings["hooks"]["Stop"][0]["hooks"][0]["command"],
        "/Applications/ELYTerminal.app/Contents/MacOS/elyterminal hook claude Stop"
    );
    let codex: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(home.join("codex/hooks.json")).expect("a read"))
            .expect("JSON");
    assert_eq!(
        codex["hooks"]["Stop"][0]["hooks"][0]["command"],
        "/Applications/ELYTerminal.app/Contents/MacOS/elyterminal hook codex Stop"
    );

    for (agent, done) in agents::apply(exe, &state, false) {
        done.unwrap_or_else(|error| panic!("{}: {error:#}", agent.name()));
    }
    assert_eq!(agents::state().installed, Vec::new());
    let settings: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&claude).expect("a read")).expect("JSON");
    assert_eq!(settings, serde_json::json!({"model": "x", "hooks": {}}));
}
