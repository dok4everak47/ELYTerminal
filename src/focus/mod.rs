//! `terminai focus`: another program asks the app to show one session, over a socket of this user's own.

#[cfg(unix)]
use std::path::PathBuf;

/// The variable that points the socket elsewhere, as the tests do.
pub const CONTROL: &str = "TERMINAI_CONTROL";

mod request;
#[cfg(test)]
mod tests;

#[cfg(unix)]
mod client;
#[cfg(unix)]
mod server;

#[cfg(unix)]
pub use client::run;
pub use request::{Listed, Reply, Request, Seat, System, Terminals, Why, pick};
#[cfg(unix)]
pub use server::{close, serve};

/// The socket the app answers on, this user's alone.
#[cfg(unix)]
pub fn socket_path() -> PathBuf {
    if let Some(at) = std::env::var_os(CONTROL) {
        return PathBuf::from(at);
    }
    // SAFETY: geteuid reads the process's own credentials.
    let uid = unsafe { libc::geteuid() };
    std::env::temp_dir()
        .join(format!("terminai-control-{uid}"))
        .join("control.sock")
}

/// A platform without a socket of this kind opens the app instead, and a caller never finds it.
#[cfg(not(unix))]
pub fn run() -> Option<i32> {
    if std::env::args_os().nth(1).as_deref() != Some(std::ffi::OsStr::new("focus")) {
        return None;
    }
    eprintln!("terminai focus: no control socket on this platform");
    Some(2)
}

#[cfg(not(unix))]
pub fn serve(_: gpui::WindowHandle<crate::workspace::Workspace>, _: &mut gpui::App) {}

#[cfg(not(unix))]
pub fn close() {}
