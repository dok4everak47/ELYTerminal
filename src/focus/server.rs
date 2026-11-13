//! The control socket: a thread of its own accepts, the window answers, one line each way.

use std::{
    fs, io,
    io::{BufRead as _, BufReader, Write as _},
    os::unix::{
        fs::{DirBuilderExt as _, PermissionsExt as _},
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, OnceLock, mpsc},
    thread,
    time::Duration,
};

use futures::{
    StreamExt as _,
    channel::mpsc::{UnboundedSender, unbounded},
};
use gpui::{App, WindowHandle};

use super::{Reply, Request, Why, socket_path};
use crate::workspace::Workspace;

/// How long a caller waits for the app, and the app for the window.
const ANSWER: Duration = Duration::from_secs(1);

/// How long a caller's line may be.
const LINE: u64 = 4096;

/// One request waiting on the window, and where its answer goes.
struct Ask {
    request: Request,
    reply: mpsc::Sender<Reply>,
}

/// Answers `terminai focus` for the window `window`, on a socket of this user's own.
pub fn serve(window: WindowHandle<Workspace>, cx: &mut App) {
    let (asks, mut queue) = unbounded::<Ask>();
    let path = match listen(asks) {
        Ok(path) => path,
        Err(error) => {
            log::error!("focus: no control socket: {error}");
            return;
        }
    };
    log::info!("focus: listening on {}", path.display());
    *open() = Some(path);
    cx.spawn(async move |cx| {
        while let Some(ask) = queue.next().await {
            let answer = cx.update(|cx| {
                window
                    .update(cx, |workspace, window, cx| {
                        workspace.focus_request(&ask.request, window, cx)
                    })
                    .ok()
            });
            if let Some(reply) = answer {
                let _ = ask.reply.send(reply);
            }
        }
    })
    .detach();
}

/// Drops the socket as the app quits, so the next start binds cleanly.
pub fn close() {
    let Some(path) = open().take() else {
        return;
    };
    match fs::remove_file(&path) {
        Ok(()) => log::info!("focus: socket {} removed", path.display()),
        Err(error) => log::warn!("focus: cannot remove {}: {error}", path.display()),
    }
}

/// The socket the app answers on, once it listens.
fn open() -> MutexGuard<'static, Option<PathBuf>> {
    static PATH: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();
    PATH.get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|held| held.into_inner())
}

/// Binds the socket and sets the thread that accepts answers on it.
fn listen(asks: UnboundedSender<Ask>) -> io::Result<PathBuf> {
    let path = socket_path();
    listen_at(path.clone(), asks)?;
    Ok(path)
}

/// Binds the socket at `path`, with the folder that holds it this user's alone.
fn listen_at(path: PathBuf, asks: UnboundedSender<Ask>) -> io::Result<()> {
    let Some(dir) = path.parent().map(Path::to_path_buf) else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "focus: the socket has no folder",
        ));
    };
    private(&dir)?;
    let listener = bind(&path)?;
    // The folder is this user's alone, which is what keeps another user's connect out; the mode says so too.
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
    thread::Builder::new()
        .name("focus".into())
        .spawn(move || accept(listener, asks))?;
    Ok(())
}

/// `dir` at 0700, made if it is not there; a link or a file in its place is refused, never followed.
fn private(dir: &Path) -> io::Result<()> {
    match fs::symlink_metadata(dir) {
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("focus: {} is no folder", dir.display()),
            ));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(dir)?;
        }
        Err(error) => return Err(error),
    }
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
}

/// Binds `path`, clearing a socket a crash left behind; one that still answers is another app, left alone.
fn bind(path: &Path) -> io::Result<UnixListener> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("focus: {} is a link", path.display()),
            ));
        }
        Ok(_) | Err(_) => {}
    }
    match UnixListener::bind(path) {
        Ok(listener) => Ok(listener),
        Err(error) if error.kind() == io::ErrorKind::AddrInUse => {
            if UnixStream::connect(path).is_ok() {
                return Err(io::Error::new(
                    io::ErrorKind::AddrInUse,
                    format!("focus: another TermiNai answers on {}", path.display()),
                ));
            }
            fs::remove_file(path)?;
            UnixListener::bind(path)
        }
        Err(error) => Err(error),
    }
}

/// Answers every caller in turn: one line in, one line out, then the connection closes.
fn accept(listener: UnixListener, asks: UnboundedSender<Ask>) {
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                if let Err(error) = answer(stream, &asks) {
                    log::debug!("focus: a caller went unanswered: {error}");
                }
            }
            Err(error) => log::error!("focus: cannot accept: {error}"),
        }
    }
}

fn answer(mut stream: UnixStream, asks: &UnboundedSender<Ask>) -> io::Result<()> {
    stream.set_read_timeout(Some(ANSWER))?;
    stream.set_write_timeout(Some(ANSWER))?;
    let mut line = String::new();
    std::io::Read::take(BufReader::new(stream.try_clone()?), LINE).read_line(&mut line)?;
    let reply = match serde_json::from_str::<Request>(line.trim()) {
        Ok(request) if !request.empty() => {
            let (reply, heard) = mpsc::channel();
            asks.unbounded_send(Ask { request, reply }).map_err(|_| {
                io::Error::new(io::ErrorKind::BrokenPipe, "focus: no window listens")
            })?;
            // No answer in time reads as no app, which the caller falls back from.
            heard.recv_timeout(ANSWER).ok()
        }
        Ok(_) | Err(_) => Some(Reply::refused(Why::BadJson)),
    };
    let Some(reply) = reply else {
        return Ok(());
    };
    let mut body = serde_json::to_string(&reply)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    body.push('\n');
    stream.write_all(body.as_bytes())
}

#[cfg(test)]
mod tests {
    use std::{
        io::{BufRead as _, Write as _},
        os::unix::fs::PermissionsExt as _,
    };

    use super::*;

    /// A folder of this test's own, dropped as it ends.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let at =
                std::env::temp_dir().join(format!("terminai-focus-{name}-{}", std::process::id()));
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
        let scratch = Scratch::new("private");
        let (asks, _queue) = unbounded::<Ask>();
        listen_at(scratch.socket(), asks).expect("a socket");
        assert_eq!(mode(&scratch.socket()), 0o600);
        assert_eq!(mode(&scratch.0), 0o700);
    }

    #[test]
    fn a_line_the_app_cannot_read_is_answered_as_bad_json() {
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
        let scratch = Scratch::new("live");
        let (asks, _queue) = unbounded::<Ask>();
        listen_at(scratch.socket(), asks).expect("a socket");
        let (second, _also) = unbounded::<Ask>();
        let error = listen_at(scratch.socket(), second).expect_err("a refusal");
        assert!(error.to_string().contains("another TermiNai"), "{error}");
    }

    #[test]
    fn a_socket_a_crash_left_behind_is_replaced() {
        let scratch = Scratch::new("stale");
        fs::create_dir_all(&scratch.0).expect("a folder");
        // Bound and dropped without the app: the file stays, nothing answers it.
        drop(UnixListener::bind(scratch.socket()).expect("a socket"));
        assert!(UnixStream::connect(scratch.socket()).is_err());
        let (asks, _queue) = unbounded::<Ask>();
        listen_at(scratch.socket(), asks).expect("a socket in its place");
        assert!(UnixStream::connect(scratch.socket()).is_ok());
    }
}
