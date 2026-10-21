use std::path::Path;

use super::*;

fn args(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_string()).collect()
}

#[test]
fn an_agent_is_named_by_the_executable_or_by_its_first_two_arguments() {
    // A native binary keeps its own name.
    assert_eq!(
        of(Some(Path::new("/usr/local/bin/crush")), &[]),
        Some(Agent::Crush)
    );
    // A wrapper that execs another program, as nix's does with `exec -a claude`.
    assert_eq!(
        of(
            Some(Path::new("/nix/store/x-bash/bin/bash")),
            &args(&["claude", "--resume"])
        ),
        Some(Agent::Claude)
    );
    // A launcher that runs a script whose path carries the name, as npm's does.
    assert_eq!(
        of(
            Some(Path::new("/usr/local/bin/node")),
            &args(&["node", "/usr/local/bin/claude", "--resume"])
        ),
        Some(Agent::Claude)
    );
    // The user's own arguments name nothing.
    assert_eq!(
        of(
            Some(Path::new("/usr/local/bin/node")),
            &args(&["node", "/x/cli.js", "claude"])
        ),
        None
    );
    assert_eq!(of(None, &[]), None);
}

#[test]
fn a_name_is_read_without_its_folders_or_its_case() {
    assert_eq!(of(Some(Path::new("/opt/CLAUDE")), &[]), Some(Agent::Claude));
    assert_eq!(of(None, &args(&["/opt/GEMINI"])), Some(Agent::Gemini));
    assert_eq!(of(Some(Path::new("/usr/bin/claudex")), &[]), None);
    assert_eq!(of(Some(Path::new("/usr/bin/claude-code")), &[]), None);
}

#[test]
fn an_app_name_finds_its_agent() {
    assert_eq!(Agent::named("hermes"), Some(Agent::Hermes));
    assert_eq!(Agent::named("Claude"), Some(Agent::Claude));
    assert_eq!(Agent::named("codex"), Some(Agent::Codex));
    assert_eq!(Agent::named("no-such-agent"), None);
}

#[test]
fn herdr_s_own_agent_ids_name_their_agents() {
    for (id, agent) in [
        ("pi", Agent::Pi),
        ("omp", Agent::Omp),
        ("devin", Agent::Devin),
        ("kilo", Agent::Kilo),
        ("qodercli", Agent::Qoder),
        ("letta", Agent::Letta),
        ("cursor", Agent::Cursor),
        ("mastracode", Agent::Mastra),
        ("antigravity-cli", Agent::Antigravity),
        ("grok", Agent::Grok),
    ] {
        assert_eq!(Agent::named(id), Some(agent), "{id}");
    }
    assert_eq!(Agent::named("no-such-agent"), None);
}

#[test]
fn a_report_s_group_leaving_clears_it_and_a_first_sight_does_not() {
    assert!(!left(Some(7), Some(7)), "the reporter still leads");
    assert!(!left(None, Some(7)), "a group seen for the first time");
    assert!(left(Some(7), Some(8)), "the shell took the foreground back");
    assert!(left(Some(7), None), "nothing leads any more");
    assert!(!left(None, None));
}
