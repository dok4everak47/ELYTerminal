//! `terminai focus` and `terminai list` against a listener standing in for the app, and against no app at all.

use std::{
    env, fs,
    io::{BufRead as _, BufReader, Write as _},
    os::unix::net::UnixListener,
    path::{Path, PathBuf},
    process::{Command, Output},
    thread::{self, JoinHandle},
};

/// A folder of this test's own, dropped when it ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let at = env::temp_dir().join(format!("terminai-focus-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&at);
        fs::create_dir_all(&at).expect("a scratch folder");
        Self(at)
    }

    fn socket(&self) -> PathBuf {
        self.0.join("control.sock")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Binds `at` and answers the first caller with `reply`, handing back the line it sent.
fn stub(at: &Path, reply: &'static str) -> JoinHandle<String> {
    let listener = UnixListener::bind(at).expect("a socket");
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("a caller");
        let mut line = String::new();
        BufReader::new(stream.try_clone().expect("a reader"))
            .read_line(&mut line)
            .expect("a line");
        stream.write_all(reply.as_bytes()).expect("a reply");
        line
    })
}

fn run(mode: &str, at: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_terminai"))
        .arg(mode)
        .args(args)
        .env("TERMINAI_CONTROL", at)
        .output()
        .expect("terminai runs")
}

fn code(output: &Output) -> i32 {
    output.status.code().expect("an exit code")
}

#[test]
fn a_shown_session_exits_zero_and_says_nothing() {
    let scratch = Scratch::new("shown");
    let asked = stub(&scratch.socket(), "{\"ok\":true,\"index\":2}\n");
    let output = run("focus", &scratch.socket(), &["--tty", "/dev/ttys004"]);
    assert_eq!(code(&output), 0);
    assert!(output.stdout.is_empty());
    assert_eq!(
        asked.join().expect("the stub ends"),
        "{\"tty\":\"/dev/ttys004\"}\n"
    );
}

#[test]
fn a_session_the_app_cannot_name_exits_one() {
    let scratch = Scratch::new("missing");
    let _asked = stub(&scratch.socket(), "{\"ok\":false,\"why\":\"no-session\"}\n");
    let output = run("focus", &scratch.socket(), &["--tty", "/dev/ttys099"]);
    assert_eq!(code(&output), 1);
}

#[test]
fn a_request_the_app_cannot_read_exits_three() {
    let scratch = Scratch::new("bad");
    let _asked = stub(&scratch.socket(), "{\"ok\":false,\"why\":\"bad-json\"}\n");
    let output = run("focus", &scratch.socket(), &["--pid", "4711"]);
    assert_eq!(code(&output), 3);
}

#[test]
fn no_app_listening_exits_two() {
    let scratch = Scratch::new("nothing");
    let output = run("focus", &scratch.socket(), &["--tty", "/dev/ttys004"]);
    assert_eq!(code(&output), 2);
    assert!(!output.stderr.is_empty());
}

#[test]
fn naming_nothing_exits_three_without_asking() {
    let scratch = Scratch::new("empty");
    // Nothing listens here, so a connection attempt would answer 2 instead.
    let output = run("focus", &scratch.socket(), &[]);
    assert_eq!(code(&output), 3);
}

#[test]
fn a_pid_that_names_no_process_exits_three() {
    let scratch = Scratch::new("pid");
    // Nothing listens here, so a request the CLI refused would have exited 2 if it were sent.
    for pid in ["0", "4294967295"] {
        let output = run("focus", &scratch.socket(), &["--pid", pid]);
        assert_eq!(code(&output), 3, "pid {pid}");
    }
}

#[test]
fn the_list_flag_is_no_jump() {
    let scratch = Scratch::new("flag");
    // `--list` names no session, and a connection attempt would answer 2 instead.
    let output = run("focus", &scratch.socket(), &["--list"]);
    assert_eq!(code(&output), 3);
}

#[test]
fn the_list_prints_every_session_as_json() {
    let scratch = Scratch::new("list");
    let asked = stub(
        &scratch.socket(),
        "{\"ok\":true,\"sessions\":[{\"tty\":\"/dev/ttys004\",\"folder\":\"/x/y\",\"title\":\"zsh\",\"focused\":true}]}\n",
    );
    let output = run("list", &scratch.socket(), &["--json"]);
    assert_eq!(code(&output), 0);
    let said = String::from_utf8(output.stdout).expect("text");
    let list: serde_json::Value = serde_json::from_str(&said).expect("a list");
    assert_eq!(list[0]["tty"], "/dev/ttys004");
    assert_eq!(list[0]["folder"], "/x/y");
    assert_eq!(list[0]["title"], "zsh");
    assert_eq!(list[0]["focused"], true);
    assert_eq!(asked.join().expect("the stub ends"), "{\"list\":true}\n");
}

#[test]
fn the_list_reads_as_lines_without_json() {
    let scratch = Scratch::new("lines");
    let _asked = stub(
        &scratch.socket(),
        "{\"ok\":true,\"sessions\":[{\"tty\":\"/dev/ttys004\",\"folder\":\"/x/y\",\"title\":\"zsh\",\"focused\":true},{\"folder\":\"/z\",\"title\":\"vim\",\"focused\":false}]}\n",
    );
    let output = run("list", &scratch.socket(), &[]);
    assert_eq!(code(&output), 0);
    let said = String::from_utf8(output.stdout).expect("text");
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines[0], "*  /dev/ttys004  /x/y  zsh");
    // A session whose terminal is unknown shows a dash, not a blank, and so does an unfocused one.
    assert_eq!(lines[1], "-  -  /z  vim");
}

#[test]
fn a_list_the_app_never_answers_exits_two() {
    let scratch = Scratch::new("silent");
    let output = run("list", &scratch.socket(), &[]);
    assert_eq!(code(&output), 2);
}
