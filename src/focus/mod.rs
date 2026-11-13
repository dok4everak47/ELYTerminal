//! `terminai focus`: another program asks the app to show one session, over a socket of this user's own.

use std::path::PathBuf;

/// The variable that points the socket elsewhere, as the tests do.
pub const CONTROL: &str = "TERMINAI_CONTROL";

mod client;
mod request;
mod server;
#[cfg(test)]
mod tests;

pub use client::run;
pub use request::{Listed, Reply, Request, Seat, System, Terminals, Why, pick, runs};
pub use server::{close, serve};

/// The socket the app answers on, this user's alone.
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
