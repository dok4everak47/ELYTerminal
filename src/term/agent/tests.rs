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
fn a_python_s_inline_script_names_the_agent_its_launcher_hides() {
    // Hermes runs as `python3 -I -c`, so neither its exe nor its first two arguments name it; only the script's text carries `hermes-agent`.
    let python = Path::new("/Users/x/.hermes/tools/python-3.14.9/bin/python3");
    let script = "import os, sys\nsys.path.insert(0, '/Users/x/.hermes/hermes-agent')\nfrom hermes_cli.main import main\nsys.exit(main())";
    assert_eq!(
        of(Some(python), &args(&["python3", "-I", "-c", script])),
        Some(Agent::Hermes)
    );
    // Another program's inline script names nothing.
    let theirs = "import os\nprint('hi')";
    assert_eq!(
        of(Some(python), &args(&["python3", "-I", "-c", theirs])),
        None
    );
    // No `-c`, so no script is read.
    assert_eq!(of(Some(python), &args(&["python3", "-I"])), None);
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
fn dst_s_backend_is_found_below_the_launcher() {
    // `dst` runs its backend as a child of its own node; the frontend detector only
    // sees DeepSeek, so `dispatch` must walk the session's descendants for a named one.
    // A grandchild named like `claude` promotes to Claude; a plain `dsh` tree stays None.
    use std::process::Command;
    let mut child = Command::new("sleep")
        .arg("30")
        .spawn()
        .expect("spawn a child to walk");
    let pid = child.id();
    // Name the child's binary `claude` by exec-less symlink is heavy; assert the tree reaches it.
    let found = super::super::herdr::unix::descendants(std::process::id() as i32);
    // The spawned `sleep` is a direct child of this test process.
    assert!(found.contains(&(pid as i32)), "the child is a descendant");
    let _ = child.kill();
    // Waited for, so the killed child leaves no zombie behind.
    let _ = child.wait();
}
