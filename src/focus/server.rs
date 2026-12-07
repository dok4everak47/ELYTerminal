//! The control socket: a thread of its own accepts, the window answers, one line each way.

use std::{
    fs,
    io::{self, BufRead as _, BufReader, Write as _},
    os::{
        fd::AsRawFd as _,
        unix::{
            fs::{DirBuilderExt as _, MetadataExt as _, PermissionsExt as _},
            net::{UnixListener, UnixStream},
        },
    },
    path::{Path, PathBuf},
    sync::{
        Mutex, MutexGuard, OnceLock,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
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

/// How many callers may be answered at once; past this a caller is closed rather than given a thread.
const CALLERS: usize = 8;

/// The callers being answered now.
static ANSWERING: AtomicUsize = AtomicUsize::new(0);

/// Holds one caller's place, given back as the answer ends.
struct Place;

impl Drop for Place {
    fn drop(&mut self) {
        ANSWERING.fetch_sub(1, Ordering::Relaxed);
    }
}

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
    // The folder and the kernel's peer check keep another user's connect out; the mode says so too.
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
    thread::Builder::new()
        .name("focus".into())
        .spawn(move || accept(listener, asks))?;
    Ok(())
}

/// `dir` at 0700, made if it is not there; a link, a file or another user's folder is refused,
/// and a folder this user already has keeps the mode they gave it.
fn private(dir: &Path) -> io::Result<()> {
    match fs::symlink_metadata(dir) {
        Ok(meta) if meta.is_dir() => {
            // SAFETY: geteuid reads the process's own credentials.
            let mine = unsafe { libc::geteuid() };
            if meta.uid() != mine {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    format!("focus: {} belongs to another user", dir.display()),
                ));
            }
            Ok(())
        }
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("focus: {} is no folder", dir.display()),
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir),
        Err(error) => Err(error),
    }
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

/// Answers each caller on a thread of its own, so one that never writes holds nothing else up.
fn accept(listener: UnixListener, asks: UnboundedSender<Ask>) {
    for stream in listener.incoming() {
        let stream = match stream {
            Ok(stream) => stream,
            Err(error) => {
                log::error!("focus: cannot accept: {error}");
                continue;
            }
        };
        if !ours(&stream) {
            log::warn!("focus: a caller is not this user; dropped");
            continue;
        }
        if ANSWERING.fetch_add(1, Ordering::Relaxed) >= CALLERS {
            ANSWERING.fetch_sub(1, Ordering::Relaxed);
            log::warn!("focus: {CALLERS} callers are this app's limit; one turned away");
            continue;
        }
        let place = Place;
        let asked = asks.clone();
        let spawned = thread::Builder::new()
            .name("focus-call".into())
            .spawn(move || {
                let _place = place;
                if let Err(error) = answer(stream, &asked) {
                    log::debug!("focus: a caller went unanswered: {error}");
                }
            });
        if let Err(error) = spawned {
            log::error!("focus: cannot answer a caller: {error}");
        }
    }
}

/// Whether the caller on `stream` is this user, as the kernel names it.
#[cfg(target_os = "macos")]
fn ours(stream: &UnixStream) -> bool {
    let (mut uid, mut gid) = (0 as libc::uid_t, 0 as libc::gid_t);
    // SAFETY: getpeereid writes the peer's credentials of a connected socket into these.
    unsafe {
        libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) == 0 && uid == libc::geteuid()
    }
}

/// Linux's `SO_PEERCRED`, which libc carries for other systems but not for Linux; 17 on
/// x86_64 and aarch64, the architectures this app ships.
#[cfg(target_os = "linux")]
const SO_PEERCRED: libc::c_int = 17;

/// Whether the caller on `stream` is this user, as the kernel names it.
#[cfg(target_os = "linux")]
fn ours(stream: &UnixStream) -> bool {
    let mut peer = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut size = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: SO_PEERCRED fills a ucred this call gives the length of.
    let asked = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            SO_PEERCRED,
            &mut peer as *mut libc::ucred as *mut libc::c_void,
            &mut size,
        )
    };
    asked == 0 && peer.uid == unsafe { libc::geteuid() }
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
mod tests;
