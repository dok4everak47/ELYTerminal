use std::{
    io::{BufRead as _, Write as _},
    os::unix::fs::PermissionsExt as _,
};

use super::*;

/// One caller test at a time: they share the answering count and the socket the app keeps.
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn alone() -> std::sync::MutexGuard<'static, ()> {
    ONE.lock().unwrap_or_else(|held| held.into_inner())
}

/// A folder of this test's own, dropped as it ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let at = std::env::temp_dir().join(format!("terminai-focus-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&at);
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

fn mode(at: &Path) -> u32 {
    fs::metadata(at).expect("a file").permissions().mode() & 0o777
}

#[test]
fn the_socket_and_the_folder_that_holds_it_are_private() {
    let _one = alone();
    let scratch = Scratch::new("private");
    let (asks, _queue) = unbounded::<Ask>();
    listen_at(scratch.socket(), asks).expect("a socket");
    assert_eq!(mode(&scratch.socket()), 0o600);
    assert_eq!(mode(&scratch.0), 0o700);
}

#[test]
fn a_line_the_app_cannot_read_is_answered_as_bad_json() {
    let _one = alone();
    let scratch = Scratch::new("bad");
    let (asks, _queue) = unbounded::<Ask>();
    listen_at(scratch.socket(), asks).expect("a socket");
    let stream = UnixStream::connect(scratch.socket()).expect("a caller");
    let mut stream = stream;
    stream.write_all(b"not a request\n").expect("a line");
    let mut said = String::new();
    std::io::BufReader::new(stream)
        .read_line(&mut said)
        .expect("an answer");
    assert_eq!(said.trim(), r#"{"ok":false,"why":"bad-json"}"#);
}

#[test]
fn a_caller_the_window_never_answers_hears_nothing() {
    let _one = alone();
    let scratch = Scratch::new("silent");
    let (asks, _queue) = unbounded::<Ask>();
    listen_at(scratch.socket(), asks).expect("a socket");
    let mut stream = UnixStream::connect(scratch.socket()).expect("a caller");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("a timeout");
    stream
        .write_all(b"{\"tty\":\"/dev/ttys001\"}\n")
        .expect("a line");
    let mut said = String::new();
    // EOF, so the caller reads no line and falls back.
    let read = std::io::BufReader::new(stream).read_line(&mut said);
    assert_eq!(read.expect("a read"), 0);
    assert!(said.is_empty());
}

#[test]
fn a_socket_another_app_answers_on_is_not_stolen() {
    let _one = alone();
    let scratch = Scratch::new("live");
    let (asks, _queue) = unbounded::<Ask>();
    listen_at(scratch.socket(), asks).expect("a socket");
    let (second, _also) = unbounded::<Ask>();
    let error = listen_at(scratch.socket(), second).expect_err("a refusal");
    assert!(error.to_string().contains("another TermiNai"), "{error}");
}

#[test]
fn a_socket_a_crash_left_behind_is_replaced() {
    let _one = alone();
    let scratch = Scratch::new("stale");
    fs::create_dir_all(&scratch.0).expect("a folder");
    // Bound and dropped without the app: the file stays, nothing answers it.
    drop(UnixListener::bind(scratch.socket()).expect("a socket"));
    // A listener dropped in this process can answer for a moment; after that only its file is left.
    let mut stale = UnixStream::connect(scratch.socket());
    for _ in 0..20 {
        if stale.is_err() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
        stale = UnixStream::connect(scratch.socket());
    }
    assert!(
        stale.is_err(),
        "a dropped listener still answers: {stale:?}"
    );
    let (asks, _queue) = unbounded::<Ask>();
    listen_at(scratch.socket(), asks).expect("a socket in its place");
    assert!(UnixStream::connect(scratch.socket()).is_ok());
}
#[test]
fn a_stalled_caller_holds_nobody_up() {
    let _one = alone();
    let scratch = Scratch::new("stalled");
    let (asks, _queue) = unbounded::<Ask>();
    listen_at(scratch.socket(), asks).expect("a socket");
    // One caller connects and never writes a line.
    let _stalled = UnixStream::connect(scratch.socket()).expect("a caller");
    let mut stream = UnixStream::connect(scratch.socket()).expect("a caller");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("a timeout");
    stream.write_all(b"not a request\n").expect("a line");
    let mut said = String::new();
    std::io::BufReader::new(stream)
        .read_line(&mut said)
        .expect("an answer");
    assert_eq!(said.trim(), r#"{"ok":false,"why":"bad-json"}"#);
}

#[test]
fn past_the_cap_a_caller_is_turned_away_and_the_place_comes_back() {
    let _one = alone();
    let scratch = Scratch::new("cap");
    let (asks, _queue) = unbounded::<Ask>();
    listen_at(scratch.socket(), asks).expect("a socket");
    // Callers another test left give their places back first, so this test owns the count.
    for _ in 0..40 {
        if ANSWERING.load(Ordering::Relaxed) == 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let mut held = Vec::new();
    for _ in 0..CALLERS {
        held.push(UnixStream::connect(scratch.socket()).expect("a caller"));
    }
    std::thread::sleep(Duration::from_millis(200));
    let mut turned = UnixStream::connect(scratch.socket()).expect("a caller");
    turned
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("a timeout");
    turned.write_all(b"not a request\n").expect("a line");
    let mut said = String::new();
    // Closed with no line: the cap turned it away.
    assert_eq!(
        std::io::BufReader::new(turned)
            .read_line(&mut said)
            .expect("a read"),
        0
    );
    assert!(said.is_empty());
    // The stalled callers time out and give their places back, so the next caller is answered.
    drop(held);
    std::thread::sleep(Duration::from_millis(1400));
    let mut after = UnixStream::connect(scratch.socket()).expect("a caller");
    after
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("a timeout");
    after.write_all(b"not a request\n").expect("a line");
    let mut said = String::new();
    std::io::BufReader::new(after)
        .read_line(&mut said)
        .expect("an answer");
    assert_eq!(said.trim(), r#"{"ok":false,"why":"bad-json"}"#);
}

#[test]
fn a_caller_of_this_process_is_ours() {
    let _one = alone();
    let (one, _two) = UnixStream::pair().expect("a pair");
    assert!(ours(&one));
}

#[test]
fn closing_removes_the_socket() {
    let _one = alone();
    let scratch = Scratch::new("close");
    let (asks, _queue) = unbounded::<Ask>();
    listen_at(scratch.socket(), asks).expect("a socket");
    *open() = Some(scratch.socket());
    close();
    assert!(!scratch.socket().exists());
}

#[test]
fn a_folder_this_user_already_has_keeps_its_mode() {
    let _one = alone();
    let scratch = Scratch::new("kept");
    fs::create_dir_all(&scratch.0).expect("a folder");
    fs::set_permissions(&scratch.0, fs::Permissions::from_mode(0o750)).expect("a mode");
    let (asks, _queue) = unbounded::<Ask>();
    listen_at(scratch.socket(), asks).expect("a socket");
    // Another program's folder is not this app's to tighten, and 0750 still keeps strangers out.
    assert_eq!(mode(&scratch.0), 0o750);
    assert_eq!(mode(&scratch.socket()), 0o600);
}
