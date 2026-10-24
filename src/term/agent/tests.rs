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
fn deepseek_s_launcher_names_it_where_its_script_s_own_name_does_not() {
    // The harness's own launcher: `dsh` execs node on `bin.js`, so the script is all node.
    assert_eq!(
        of(
            Some(Path::new("/opt/homebrew/bin/node")),
            &args(&[
                "node",
                "/Users/x/Project/deepseek-harness/apps/cli/lib/bin.js",
                "web"
            ])
        ),
        Some(Agent::DeepSeek)
    );
    // npm's install puts the package's folder in the same place.
    assert_eq!(
        of(
            Some(Path::new("/usr/local/bin/node")),
            &args(&[
                "node",
                "/usr/local/lib/node_modules/@deepseek-ai/dsh/lib/bin.js"
            ])
        ),
        Some(Agent::DeepSeek)
    );
    assert_eq!(
        of(Some(Path::new("/usr/local/bin/dsh")), &[]),
        Some(Agent::DeepSeek)
    );
    // A wrapper that sets its own name, as nix's does.
    assert_eq!(
        of(
            Some(Path::new("/nix/store/x/bin/node")),
            &args(&["dsh", "web"])
        ),
        Some(Agent::DeepSeek)
    );
    // Another program's script is no agent, whatever it runs.
    assert_eq!(
        of(
            Some(Path::new("/usr/local/bin/node")),
            &args(&["node", "/Users/x/Project/blog/cli.js"])
        ),
        None
    );
}

#[test]
fn dsh_tui_s_launcher_names_it_where_its_script_s_own_name_does_not() {
    // npm's install puts the package's folder in the same place.
    assert_eq!(
        of(
            Some(Path::new("/opt/homebrew/bin/node")),
            &args(&[
                "node",
                "/Users/x/.local/lib/node_modules/@deepseek-harness-tui/dsh-tui/bin/dsh-tui.js"
            ])
        ),
        Some(Agent::DeepSeek)
    );
    // The command's own name, as a wrapper sets it.
    assert_eq!(
        of(Some(Path::new("/usr/local/bin/dsh-tui")), &[]),
        Some(Agent::DeepSeek)
    );
    assert_eq!(
        of(
            Some(Path::new("/nix/store/x/bin/node")),
            &args(&["dsh-tui", "web"])
        ),
        Some(Agent::DeepSeek)
    );
    // `dst` is a symlink alias for the same launcher, so argv[1] keeps the link name.
    assert_eq!(
        of(Some(Path::new("/usr/local/bin/dst")), &[]),
        Some(Agent::DeepSeek)
    );
    assert_eq!(Agent::named("dsh-tui"), Some(Agent::DeepSeek));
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
    assert_eq!(Agent::named("dsh"), Some(Agent::DeepSeek));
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

#[test]
fn dst_s_last_run_file_names_its_active_backend() {
    // The TUI writes which backend it switched to; claude and codex promote to their own agents.
    assert_eq!(
        parse_last_run(r#"{"backendId":"claude","pid":93839}"#),
        Some((Agent::Claude, Some(93839)))
    );
    assert_eq!(
        parse_last_run(r#"{"backendId":"codex"}"#),
        Some((Agent::Codex, None))
    );
    // `dsh`, absent and unknown ids keep DeepSeek — the harness's own brand.
    assert_eq!(
        parse_last_run(r#"{"backendId":"dsh","pid":1}"#),
        Some((Agent::DeepSeek, Some(1)))
    );
    assert_eq!(
        parse_last_run(r#"{"backendId":"deepseek"}"#),
        Some((Agent::DeepSeek, None))
    );
    assert_eq!(parse_last_run(r#"{"backendId":"frobnicate"}"#), None);
    // `dst` omits fields it does not need; only `backendId` is required.
    assert_eq!(parse_last_run(r#"{"backendId":"claude"}"#), Some((Agent::Claude, None)));
    assert_eq!(parse_last_run(r#"{}"#), None, "no backend id");
    assert_eq!(parse_last_run("not json"), None, "garbage");
}
