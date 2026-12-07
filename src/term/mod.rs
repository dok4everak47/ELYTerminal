use std::time::Instant;

mod agent;
mod boxes;
mod click;
mod clipboard;
pub(crate) mod consent;
mod drop;
mod find;
pub(crate) mod fonts;
pub mod frame;
mod graphics;
mod herdr;
mod images;
pub mod ink;
pub mod input;
pub mod keys;
mod links;
#[cfg(target_os = "macos")]
pub mod mac;
mod marks;
pub mod mouse;
mod notify;
pub(crate) mod paint;
mod paints;
mod place;
mod pointer;
mod prompts;
mod pty;
mod reports;
pub mod resume;
mod scrollbar;
pub mod shell;
pub(crate) mod status;
mod tap;
pub(crate) mod terminfo;
mod titles;
mod unix;
pub(crate) mod view;
pub mod zoom;

pub use agent::Agent;
pub use drop::Quote;
pub use fonts::{ICONS, MONO, load_font};
pub use pty::{Events, Launch, Listener, Pty, PtyEvent, config, fit, spawn};
pub use status::{Kind, Record, Records, State};
pub use view::{BLINK, TerminalEvent, TerminalView};

/// A command the shell ran, as its OSC 133 marks and prompt links say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    /// The numbered prompt the command was typed at, its jump target.
    pub number: u32,
    /// The line the shell read; empty when no input link marked one.
    pub text: String,
    /// Its exit status; none when the shell gave none.
    pub ended: Option<i32>,
    /// When it ended.
    pub at: Instant,
}
