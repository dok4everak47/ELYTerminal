use std::{borrow::Cow, collections::HashMap, os::fd::AsRawFd, path::PathBuf, sync::Arc};

use alacritty_terminal::{
    event::{Event, EventListener, Notify, OnResize, WindowSize},
    event_loop::{EventLoop, Msg, Notifier},
    sync::FairMutex,
    term::{Config, Term, test::TermSize},
    vte::ansi::CursorShape,
};
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};

use super::{
    drop::Quote,
    marks::Mark,
    notify::Ask,
    status::Status,
    tap::{Flags, Tapped},
};
use crate::settings::{CursorStyle, Settings};

/// What a session hears from its pty.
#[derive(Debug)]
pub enum PtyEvent {
    Term(Event),
    Folder(PathBuf),
    /// The private modes a program set, as the tap follows them.
    Modes(Flags),
    /// Mode 2026: a program began a batch of synchronized screen updates, or ended one.
    Sync(bool),
    Mark(Mark),
    /// A program's status, OSC 7501.
    Status(Status),
    /// A notification or progress, OSC 9, 777 or 99.
    Ask(Ask),
    /// A title a program set, in the output's order: OSC 0 or 2, or the title stack's pop.
    Title(String),
    /// A full reset, `ESC c`.
    Reset,
    /// A kitty graphics action, its APC body as the tap scanned it.
    Graphics(Vec<u8>),
    /// CSI 16 t: a program asks the cell's size in pixels before it draws images.
    CellSize,
    /// CSI > q: a program asks the terminal's name and version.
    Version,
    /// CSI 19 t: a program asks the screen's size in characters.
    ScreenChars,
    /// CSI ? 6 n (DECXCPR): a program asks where the cursor stands, and on which page.
    CursorPage,
    /// CSI Ps $ p: a program asks whether an ANSI mode stands set.
    Decrqm(u32),
    /// CSI 8 ; rows ; cols t: a program asks the window to take that grid.
    ResizeWindow(u32, u32),
    /// OSC 7577: a program reports how to resume it, its body as written.
    Resume(Vec<u8>),
    /// CSI ? 998 n: a program asks whether the view stands visible.
    Visible,
    /// CSI ? 2026 $ p: a program asks whether the terminal holds a batch of updates.
    SyncQuery,
}

/// Hands the grid's events to the session; `pid` names the program in logs.
#[derive(Clone)]
pub struct Listener {
    sender: UnboundedSender<PtyEvent>,
    pid: u32,
}

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        if let Event::ChildExit(status) = &event {
            log::info!("pty {}: the program ended, {status}", self.pid);
        }
        if self.sender.unbounded_send(PtyEvent::Term(event)).is_err() {
            log::debug!("pty {}: an event after its session closed", self.pid);
        }
    }
}

/// A program, the folder it starts in, and variables over the app's own.
#[derive(Clone, Debug)]
pub struct Launch {
    /// None runs the login shell.
    pub program: Option<(String, Vec<String>)>,
    pub cwd: PathBuf,
    pub env: Vec<(String, String)>,
    /// Shell integration makes it report its folder.
    pub reports: bool,
    /// How its shell reads a path dropped on it.
    pub quote: Quote,
}

/// A running program on a pseudo-terminal and the grid it draws into.
pub struct Pty {
    pub term: Arc<FairMutex<Term<Listener>>>,
    pub pid: u32,
    /// The slave's path, as the OS names it: what `terminai focus --tty` asks for.
    pub tty: Option<String>,
    pub quote: Quote,
    /// The token a program proves it may report a resume command with.
    pub token: String,
    notifier: Notifier,
    master: std::fs::File,
}

/// What a pty reports, in order.
pub type Events = UnboundedReceiver<PtyEvent>;

type Raw = super::unix::Pty;

/// The grid's options from the settings: scrollback, the cursor programs start from, kitty keys.
pub fn config(settings: &Settings) -> Config {
    let shape = match settings.cursor_style {
        CursorStyle::Block => CursorShape::Block,
        CursorStyle::Bar => CursorShape::Beam,
        CursorStyle::Underline => CursorShape::Underline,
        CursorStyle::Hollow => CursorShape::HollowBlock,
    };
    Config {
        scrolling_history: settings.scrollback as usize,
        default_cursor_style: alacritty_terminal::vte::ansi::CursorStyle {
            shape,
            blinking: settings.cursor_blink,
        },
        kitty_keyboard: true,
        ..Config::default()
    }
}

/// Starts `launch` on a pty of `columns` by `lines` cells, each `cell` pixels.
pub fn spawn(
    launch: &Launch,
    (columns, lines): (usize, usize),
    cell: (u16, u16),
    config: Config,
) -> anyhow::Result<(Pty, Events)> {
    let mut env = HashMap::from([
        ("TERM".to_string(), "xterm-256color".to_string()),
        ("COLORTERM".to_string(), "truecolor".to_string()),
        // A program picks its image protocol from this; TermiNai speaks kitty graphics.
        ("TERM_PROGRAM".to_string(), "terminai".to_string()),
        // Programs such as yazi read the kitty graphics capability from kitty's own variables, not TERM_PROGRAM.
        ("KITTY_WINDOW_ID".to_string(), "1".to_string()),
        // The agents' hooks stay quiet outside this app's sessions.
        ("TERMINAI_HOOK".to_string(), "1".to_string()),
    ]);
    // macOS names the app that owns a terminal here; a session started from another one inherits that app's name.
    #[cfg(target_os = "macos")]
    env.insert(
        "__CFBundleIdentifier".to_string(),
        crate::app::APP_ID.to_string(),
    );
    if std::env::var_os("LANG").is_none() {
        env.insert("LANG".into(), "en_US.UTF-8".into());
    }
    env.extend(launch.env.iter().cloned());
    let token = super::resume::token()?;
    env.insert("OSC7577_TOKEN".into(), token.clone());
    let size = fit(columns, lines, cell);
    let raw = start(launch, env, size).map_err(|error| {
        anyhow::anyhow!(
            "pty: cannot start {:?} in {}: {error}",
            launch.program,
            launch.cwd.display()
        )
    })?;
    let pid = child_id(&raw)?;
    let master = raw
        .master()
        .map_err(|error| anyhow::anyhow!("pty {pid}: no copy of the master: {error}"))?;
    let tty = raw.tty().map(str::to_owned);
    log::info!(
        "pty {pid}: started {:?} in {} on {}",
        launch.program,
        launch.cwd.display(),
        tty.as_deref().unwrap_or("no tty")
    );
    let (sender, events) = unbounded();
    let listener = Listener {
        sender: sender.clone(),
        pid,
    };
    let grid = TermSize::new(size.num_cols.into(), size.num_lines.into());
    let term = Arc::new(FairMutex::new(Term::new(config, &grid, listener.clone())));
    let event_loop = EventLoop::new(
        term.clone(),
        listener,
        Tapped::new(raw, sender, pid),
        true,
        false,
    )?;
    let notifier = Notifier(event_loop.channel());
    event_loop.spawn();
    Ok((
        Pty {
            term,
            pid,
            tty,
            quote: launch.quote,
            token,
            notifier,
            master,
        },
        events,
    ))
}

fn start(launch: &Launch, env: HashMap<String, String>, size: WindowSize) -> std::io::Result<Raw> {
    super::unix::spawn(launch.program.as_ref(), &launch.cwd, &env, size)
}

impl Pty {
    /// Sends bytes to the program, as typing does.
    pub fn write(&self, bytes: impl Into<Cow<'static, [u8]>>) {
        self.notifier.notify(bytes.into());
    }

    /// Fits the grid and tells the program its new size; both get the same counts.
    pub fn resize(&mut self, (columns, lines): (usize, usize), cell: (u16, u16)) {
        let size = fit(columns, lines, cell);
        self.notifier.on_resize(size);
        self.term
            .lock()
            .resize(TermSize::new(size.num_cols.into(), size.num_lines.into()));
    }
}

impl Pty {
    /// The process group the program runs in the foreground.
    pub fn foreground(&self) -> std::io::Result<i32> {
        match unsafe { libc::tcgetpgrp(self.master.as_raw_fd()) } {
            group if group > 0 => Ok(group),
            0 => Err(std::io::Error::from_raw_os_error(libc::ESRCH)),
            _ => Err(std::io::Error::last_os_error()),
        }
    }
}

#[cfg(test)]
impl Pty {
    /// Whether the program reads raw keys, canonical mode off.
    pub(crate) fn reads_keys(&self) -> bool {
        use rustix_openpty::rustix::termios::{LocalModes, tcgetattr};
        let modes = tcgetattr(&self.master).expect("the pty's modes");
        !modes.local_modes.contains(LocalModes::ICANON)
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        if self.notifier.0.send(Msg::Shutdown).is_err() {
            log::debug!("pty {}: the event loop had already stopped", self.pid);
        } else {
            log::info!("pty {}: closing", self.pid);
        }
    }
}

fn child_id(pty: &Raw) -> anyhow::Result<u32> {
    Ok(pty.id())
}

/// A pty's size, at least 2 by 1; counts past what the kernel holds are cut and logged.
pub fn fit(columns: usize, lines: usize, cell: (u16, u16)) -> WindowSize {
    let cells = |count: usize, side: u16| {
        let most = (i16::MAX as u16).min(u16::MAX / side.max(1));
        let kept = u16::try_from(count).unwrap_or(u16::MAX).min(most);
        if usize::from(kept) < count {
            log::error!("pty: {count} cells of {side} px pass what a pty holds; {kept} kept");
        }
        kept
    };
    WindowSize {
        num_lines: cells(lines.max(1), cell.1),
        num_cols: cells(columns.max(2), cell.0),
        cell_width: cell.0,
        cell_height: cell.1,
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod scrollback {
    use alacritty_terminal::{event::VoidListener, grid::Dimensions, vte::ansi::Processor};

    use super::*;

    #[test]
    fn the_setting_caps_history_and_a_change_trims_it() {
        let settings = Settings {
            scrollback: 5,
            ..Settings::default()
        };
        let mut term = Term::new(config(&settings), &TermSize::new(10, 3), VoidListener);
        let mut parser: Processor = Processor::new();
        let lines: String = (1..=20).map(|line| format!("{line}\r\n")).collect();
        parser.advance(&mut term, lines.as_bytes());
        assert_eq!(term.grid().history_size(), 5);
        term.set_options(config(&Settings {
            scrollback: 2,
            ..settings
        }));
        assert_eq!(term.grid().history_size(), 2);
    }
}
