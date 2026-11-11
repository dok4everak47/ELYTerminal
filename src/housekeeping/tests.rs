//! Tests for the Background window's `ps` parsing and classification.

use super::probe::{Kind, Process, args, classify, grouped, name, parse};

fn process(pid: u32, command: &str) -> Process {
    Process {
        pid,
        ppid: 1,
        command: command.to_string(),
    }
}

#[test]
fn ps_lines_give_pid_ppid_and_the_whole_command() {
    let rows =
        parse("  123  1 /usr/bin/node /tmp/app/server.js --watch\n456 7 /bin/zsh -l\nshort\n");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].pid, 123);
    assert_eq!(rows[0].ppid, 1);
    assert_eq!(rows[0].command, "/usr/bin/node /tmp/app/server.js --watch");
    assert_eq!(rows[1].command, "/bin/zsh -l");
}

#[test]
fn the_executables_name_comes_without_its_path() {
    assert_eq!(name("/usr/local/bin/node --version"), "node");
    assert_eq!(name("codex"), "codex");
    assert_eq!(name(""), "");
}

#[test]
fn the_app_the_system_and_gui_apps_are_not_listed() {
    assert_eq!(classify("/System/Library/Frameworks/X foo"), None);
    assert_eq!(classify("/usr/libexec/secd"), None);
    assert_eq!(classify("/usr/sbin/syslogd"), None);
    assert_eq!(
        classify("/Applications/TermiNai.app/Contents/MacOS/terminai"),
        None
    );
    assert_eq!(
        classify("/Applications/Safari.app/Contents/MacOS/Safari"),
        None
    );
}

#[test]
fn each_kind_finds_its_processes() {
    assert_eq!(
        classify("claude --dangerously-skip-permissions"),
        Some(Kind::Agent)
    );
    assert_eq!(
        classify("/Users/x/.local/bin/codex app-server"),
        Some(Kind::Agent)
    );
    assert_eq!(
        classify("npm run dev -- --port 3000"),
        Some(Kind::DevServer)
    );
    assert_eq!(classify("/usr/bin/vite --host"), Some(Kind::DevServer));
    assert_eq!(classify("redis-server *:6379"), Some(Kind::Database));
    assert_eq!(
        classify("chrome --headless --remote-debugging-port=9222"),
        Some(Kind::Browser)
    );
    assert_eq!(classify("tail -f /tmp/app.log"), Some(Kind::Logs));
    assert_eq!(classify("limactl hostagent default"), Some(Kind::Vm));
    assert_eq!(classify("my-service --daemon"), Some(Kind::Service));
    assert_eq!(classify("cargo watch -x test"), Some(Kind::Watcher));
}

#[test]
fn an_ordinary_process_has_no_kind() {
    assert_eq!(classify("/bin/zsh -l"), None);
    assert_eq!(classify("/usr/bin/git status"), None);
}

#[test]
fn a_dev_server_is_not_a_watcher() {
    assert_eq!(classify("npm run dev -- --watch"), Some(Kind::DevServer));
}

#[test]
fn grouped_sorts_by_kind_then_name_and_drops_the_unknown() {
    let processes = vec![
        process(3, "redis-server *:6379"),
        process(1, "claude --print"),
        process(2, "/bin/zsh -l"),
        process(4, "vite --host"),
        process(5, "codex app-server"),
    ];
    let groups = grouped(&processes);
    assert_eq!(groups.len(), 3);
    assert_eq!(groups[0].0, Kind::Agent);
    assert_eq!(groups[0].1.len(), 2);
    assert_eq!(name(&groups[0].1[0].command), "claude");
    assert_eq!(groups[1].0, Kind::DevServer);
    assert_eq!(groups[2].0, Kind::Database);
}

#[test]
fn ps_args_name_the_three_columns_per_platform() {
    assert_eq!(args().len(), 2);
    assert!(args()[1].contains("pid=") && args()[1].contains("command="));
}
