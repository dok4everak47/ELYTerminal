use std::{
    collections::HashSet,
    path::PathBuf,
    process::ExitStatus,
    rc::Rc,
    time::{Duration, Instant},
};

use alacritty_terminal::{event::Event, grid::Dimensions, term::TermMode};
use futures::StreamExt;
use gpui::{
    Bounds, Context, EventEmitter, FocusHandle, Focusable, Pixels, Subscription, Task, Window,
};

use super::{
    Block,
    agent::Agent,
    click,
    find::Finder,
    frame::Frame,
    graphics::{self, Graphics},
    ink::Ink,
    input::Held,
    marks::Mark,
    pointer::Pointer,
    pty::{Events, Pty, PtyEvent, config, fit},
    reports::Notices,
    resume::Report,
    status::{Records, State},
    tap::{self, Flags},
    zoom,
};
mod blink;
pub(crate) mod clipboard;
mod consent;
mod paste;
mod presence;
mod render;
mod resize;
mod resume;
mod sync;

use render::Read;

use crate::{settings::SettingsStore, themes};

/// How long the cursor shows, then hides, while it blinks.
pub const BLINK: Duration = Duration::from_millis(600);

/// What a terminal tells its owner.
#[derive(Clone, Debug, PartialEq)]
pub enum TerminalEvent {
    Title(String),
    Folder(PathBuf),
    Bell,
    /// The state its row shows changed, to this one.
    Shows(Option<State>),
    /// The coding agent leading its foreground changed, to this one.
    Agent(Option<Agent>),
    /// A command the shell ran ended, as OSC 133 says.
    Block(Block),
    /// The resume command a program reported, or none when it left.
    Resume(Option<Report>),
    Exited(ExitStatus),
}

/// A program on a pseudo-terminal, drawn cell by cell in the theme and font the settings choose.
pub struct TerminalView {
    pub(super) pty: Pty,
    pub(super) focus: FocusHandle,
    /// Text an input method is composing, drawn at the cursor.
    pub(super) marked: Option<String>,
    /// A grid a program asked the window to take, applied at the next frame.
    pub(super) resize_to: Option<(u32, u32)>,
    /// The cursor's cell in the window, from the last layout.
    pub(super) caret: Bounds<Pixels>,
    pub(super) pointer: Pointer,
    /// The private modes a program set, as the tap follows it: its mouse, Backspace and whether it hears when the view hides.
    pub(super) modes: Flags,
    /// herdr's client leads the session, so herdr opens its panes' links.
    pub(crate) herdr: bool,
    /// herdr's socket while it runs here, which asks it to show a pane.
    pub(crate) herdr_socket: Option<std::path::PathBuf>,
    /// The coding agent leading the session's foreground; none while its program names none.
    pub(crate) agent: Option<Agent>,
    /// The group that led when the program last reported through OSC 7501.
    pub(crate) report_group: Option<i32>,
    /// The app the last report named, kept while its group still leads.
    pub(crate) report_app: Option<String>,
    /// Keys whose press this terminal saw, so their releases may go out.
    pub(super) held: HashSet<Held>,
    pub(super) finder: Option<Finder>,
    pub(super) size: (usize, usize),
    /// How many folders the program has reported.
    pub(super) reports: u64,
    /// What programs say they are doing, OSC 7501.
    pub(super) records: Records,
    /// The inline images a program sent through the kitty graphics protocol.
    pub(super) graphics: Graphics,
    /// The status its shell's last command ended with; none before one, or when it gave none.
    pub(super) ended: Option<i32>,
    /// A command started, as OSC 133 C says, since the last one ended.
    pub(super) ran: bool,
    /// Where the shell stands, as its OSC 133 marks say.
    pub(super) shell: click::Shell,
    /// A command to type once, when the shell next draws a prompt.
    pub(super) startup: Option<String>,
    /// The resume command a program reported, while it still runs.
    pub(super) resume: Option<Report>,
    /// The system notifications it posted.
    pub(super) notices: Notices,
    /// A paste waiting on its question, while one is asked.
    pub(super) paste: Option<paste::Asked>,
    /// A program's clipboard write waiting on its question.
    pub(super) clipboard: Option<clipboard::Asked>,
    /// The program's title; empty while it names none.
    pub(super) title: String,
    /// It is the session shown.
    pub(super) front: bool,
    /// Its window is active.
    pub(super) active: bool,
    /// What the last visibility report said; a program hears a change, not a state it did not know.
    reported: bool,
    cell: (u16, u16),
    /// The last frame's buffer, reused when its paint is done to skip a fresh heap allocation.
    last_frame: Option<Rc<Frame>>,
    /// What that frame was read with: a render that changes none of it reads nothing.
    read_with: Option<Read>,
    /// The grid changed since that frame: output arrived, or the grid took a new size.
    stale: bool,
    /// Mode 2026: the moment the batch a program holds its screen updates for began.
    batching: Option<Instant>,
    /// Focused in an active window, as the program last heard.
    focused: bool,
    blinking: bool,
    shown: bool,
    _events: Task<()>,
    _blink: Task<()>,
    _herdr: Task<()>,
    _agent: Task<()>,
    _focus: [Subscription; 3],
    _settings: Subscription,
    _zoom: Subscription,
}

impl EventEmitter<TerminalEvent> for TerminalView {}

impl Focusable for TerminalView {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TerminalView {
    /// Draws `pty`; the first layout fits its grid to the box.
    pub fn new(pty: Pty, events: Events, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let size = {
            let term = pty.term.lock();
            (term.columns(), term.screen_lines())
        };
        let focus = cx.focus_handle().tab_stop(false);
        let refocus =
            |view: &mut Self, window: &mut Window, cx: &mut Context<Self>| view.refocus(window, cx);
        Self {
            pty,
            _focus: [
                cx.observe_window_activation(window, refocus),
                cx.on_focus(&focus, window, refocus),
                cx.on_blur(&focus, window, refocus),
            ],
            focus,
            marked: None,
            resize_to: None,
            caret: Bounds::default(),
            pointer: Pointer::default(),
            modes: Flags::default(),
            herdr: false,
            herdr_socket: None,
            agent: None,
            report_group: None,
            report_app: None,
            held: HashSet::new(),
            finder: None,
            size,
            reports: 0,
            records: Records::default(),
            graphics: Graphics::default(),
            read_with: None,
            stale: true,
            ended: None,
            ran: false,
            shell: click::Shell::Busy,
            startup: None,
            resume: None,
            notices: Notices::default(),
            paste: None,
            clipboard: None,
            title: String::new(),
            front: true,
            active: false,
            reported: false,
            cell: (8, 16),
            last_frame: None,
            batching: None,
            focused: false,
            blinking: false,
            shown: true,
            _events: Self::pump(events, cx),
            _blink: Self::blink(cx),
            _herdr: super::herdr::follow(cx),
            _agent: super::agent::follow(cx),
            _settings: cx.observe_global::<SettingsStore>(|view, cx| {
                view.pty
                    .term
                    .lock()
                    .set_options(config(SettingsStore::get(cx)));
                view.search(false, cx);
                cx.notify();
            }),
            _zoom: cx.observe_global::<zoom::Enlarged>(|_, cx| cx.notify()),
        }
    }

    pub fn pid(&self) -> u32 {
        self.pty.pid
    }

    /// The terminal's slave, as the OS names it: what another program names this session by.
    pub fn tty(&self) -> Option<&str> {
        self.pty.tty.as_deref()
    }

    /// What programs in this terminal say they are doing.
    /// The screen as a peek draws it: the frame it shows now, and the ink it paints with.
    pub(crate) fn screen(
        &self,
        theme: &crate::themes::TerminalTheme,
        contrast: f32,
    ) -> (Frame, crate::term::ink::Ink) {
        let term = self.pty.term.lock();
        let ink = crate::term::ink::Ink::new(theme, term.colors(), contrast);
        (crate::term::frame::frame(&term, &ink, &[]), ink)
    }

    pub fn records(&self) -> &Records {
        &self.records
    }

    /// The status its shell's last command ended with.
    pub fn ended(&self) -> Option<i32> {
        self.ended
    }

    /// Whether it is the session shown: one shown in an active window posts no notification.
    /// Types `command` once, when the shell next draws a prompt.
    pub fn type_at_prompt(&mut self, command: String) {
        self.startup = Some(command);
    }

    /// Types `command` at the first prompt, keeping `report` until the program leaves or reports again.
    pub fn resume_with(&mut self, report: Report, command: String) {
        self.startup = Some(command);
        self.resume = Some(report);
    }

    /// How the session's shell reads a typed word.
    pub fn quote(&self) -> super::drop::Quote {
        self.pty.quote
    }

    /// Whether the shell reads a line on the main screen, so a typed command would run.
    pub fn reads_command(&self) -> bool {
        let alternate = self.pty.term.lock().mode().contains(TermMode::ALT_SCREEN);
        click::typing(self.shell, alternate)
    }

    /// Types `text` and Enter when the shell reads a line; false when it does not.
    pub fn run_command(&self, text: &str) -> bool {
        if !self.reads_command() {
            return false;
        }
        self.pty.write(click::line(text));
        true
    }

    /// Types `text` and Enter into the program, as a prompt to a running agent.
    pub fn send_prompt(&self, text: &str) {
        self.pty.write(click::line(text));
    }

    pub fn set_front(&mut self, front: bool) {
        self.front = front;
        self.announce();
    }

    fn pump(mut events: Events, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |view, cx| {
            while let Some(first) = events.next().await {
                let mut batch = vec![first];
                while let Ok(more) = events.try_recv() {
                    batch.push(more);
                }
                if view.update(cx, |view, cx| view.handle(batch, cx)).is_err() {
                    break;
                }
            }
        })
    }

    /// Fits the grid to `columns` by `lines`; true when the size changed.
    pub(super) fn fit(&mut self, columns: usize, lines: usize, cx: &mut Context<Self>) -> bool {
        let fitted = fit(columns, lines, self.cell);
        let size = (usize::from(fitted.num_cols), usize::from(fitted.num_lines));
        if size == self.size {
            return false;
        }
        self.size = size;
        self.stale = true;
        self.pty.resize(size, self.cell);
        log::debug!("terminal {}: {} by {}", self.pty.pid, size.0, size.1);
        self.search(false, cx);
        true
    }

    fn handle(&mut self, events: Vec<PtyEvent>, cx: &mut Context<Self>) {
        // Whatever the event, the grid it names may differ from the frame the last render read.
        self.stale = true;
        let drawn = events
            .iter()
            .any(|event| matches!(event, PtyEvent::Term(Event::Wakeup)));
        for event in events {
            match event {
                PtyEvent::Folder(folder) => {
                    self.reports += 1;
                    cx.emit(TerminalEvent::Folder(folder));
                }
                PtyEvent::Term(event) => self.term_event(event, cx),
                PtyEvent::Modes(flags) => self.modes_changed(flags, cx),
                PtyEvent::Sync(open) => self.batched(open, cx),
                // D ends the command: the shell reads no line, though a shell sending no C never said it ran one.
                PtyEvent::Mark(Mark::Done(status)) => {
                    self.shell = self.shell.done();
                    self.finished(status, cx);
                }
                // A new prompt ends what was working, waiting or idle; done and error stay.
                PtyEvent::Mark(Mark::Prompt(click)) => {
                    self.shell = click::Shell::Prompting(click);
                    if let Some(command) = self.startup.take() {
                        self.pty.write(format!("{command}\r").into_bytes());
                        log::info!(
                            "terminal {}: runs {command:?} at its first prompt",
                            self.pty.pid
                        );
                    }
                    self.records.prompt();
                    self.restate(cx);
                }
                PtyEvent::Mark(Mark::Output) => (self.ran, self.shell) = (true, click::Shell::Busy),
                PtyEvent::Mark(Mark::Input) => self.shell = self.shell.reads(),
                PtyEvent::Status(status) => self.heard(status, cx),
                PtyEvent::Ask(ask) => {
                    self.ask(ask, cx);
                    self.restate(cx);
                }
                PtyEvent::Title(title) => {
                    self.title.clone_from(&title);
                    cx.emit(TerminalEvent::Title(title));
                }
                PtyEvent::Graphics(body) => {
                    // The cursor's own line, not the row it shows on, so a placement scrolls with its text.
                    let caret = {
                        let term = self.pty.term.lock();
                        let cursor = term.grid().cursor.point;
                        (cursor.line.0, cursor.column.0)
                    };
                    let pid = self.pty.foreground().unwrap_or(0);
                    let reply = self.graphics.apply(graphics::read(&body), pid, caret);
                    if let Some(reply) = reply {
                        self.pty.write(reply);
                    }
                }
                PtyEvent::Resume(body) => self.resumed(&body, cx),
                PtyEvent::CellSize => self.pty.write(graphics::reply(self.cell, false)),
                PtyEvent::Version => self.pty.write(graphics::reply(self.cell, true)),
                PtyEvent::ResizeWindow(rows, columns) => {
                    self.resize_to = Some((rows, columns));
                    cx.notify();
                }
                PtyEvent::ScreenChars => {
                    let (rows, columns) = {
                        let term = self.pty.term.lock();
                        (term.screen_lines(), term.columns())
                    };
                    self.pty.write(tap::screen_chars(rows, columns));
                }
                PtyEvent::CursorPage => {
                    let (row, column) = {
                        let term = self.pty.term.lock();
                        let at = term.grid().cursor.point;
                        (at.line.0, at.column.0)
                    };
                    self.pty.write(tap::cursor_page(row, column));
                }
                PtyEvent::Decrqm(mode) => {
                    let set = {
                        let term = self.pty.term.lock();
                        let modes = term.mode();
                        match mode {
                            4 => Some(modes.contains(TermMode::INSERT)),
                            20 => Some(modes.contains(TermMode::LINE_FEED_NEW_LINE)),
                            _ => None,
                        }
                    };
                    self.pty.write(tap::decrqm(mode, set));
                }
                PtyEvent::Visible => self.pty.write(tap::visibility(self.visible())),
                PtyEvent::SyncQuery => self.answered_2026(),
                PtyEvent::Reset => {
                    self.records.reset();
                    self.graphics.reset();
                    self.title.clear();
                    cx.emit(TerminalEvent::Title(String::new()));
                    self.restate(cx);
                }
            }
        }
        // A prompt answered elsewhere leaves its blocked record behind; the screen can tell.
        if drawn {
            self.retire(cx);
        }
        // ponytail: a full search per output batch while find is open; search only new lines if it lags.
        if drawn && self.finder.is_some() {
            self.search(false, cx);
        }
        // A batch holds the screen, mode 2026, until the program ends it.
        if self.batching.is_none() {
            cx.notify();
        }
    }

    fn term_event(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::Wakeup => self.shown = true,
            // The tap reads the title in the output's order; alacritty's title events come after it.
            Event::MouseCursorDirty
            | Event::CursorBlinkingChange
            | Event::Title(_)
            | Event::ResetTitle => {}
            Event::Bell => {
                log::debug!("terminal {}: a bell, kept silent", self.pty.pid);
                cx.emit(TerminalEvent::Bell);
            }
            Event::ClipboardStore(kind, text) => self.store(kind, text, cx),
            Event::ClipboardLoad(..) => log::error!(
                "terminal {}: a clipboard read arrived though OSC 52 reads are off",
                self.pty.pid
            ),
            Event::ColorRequest(index, reply) => {
                let theme = themes::active(SettingsStore::get(cx), cx.window_appearance(), cx);
                let term = self.pty.term.lock();
                let rgb = Ink::new(&theme, term.colors(), 1.0).query(index, term.colors());
                drop(term);
                self.pty.write(reply(rgb).into_bytes());
            }
            Event::TextAreaSizeRequest(reply) => {
                let size = fit(self.size.0, self.size.1, self.cell);
                self.pty.write(reply(size).into_bytes());
            }
            Event::PtyWrite(text) => self.forward(text),
            Event::ChildExit(status) => cx.emit(TerminalEvent::Exited(status)),
            Event::Exit => log::debug!("terminal {}: the grid closed", self.pty.pid),
        }
    }
}

impl TerminalView {
    /// Asks herdr to show `pane`, which the session's next snapshot follows.
    pub(crate) fn focus_herdr(&mut self, pane: String, cx: &mut Context<Self>) {
        let pid = self.pty.pid;
        let Some(socket) = self.herdr_socket.clone() else {
            log::debug!("terminal {pid}: no herdr runs here to show pane {pane}");
            return;
        };
        log::info!("terminal {pid}: asks herdr for pane {pane}");
        cx.spawn(async move |_, cx| {
            let answered = cx
                .background_executor()
                .spawn(async move { super::herdr::focus(&socket, &pane) })
                .await;
            if let Err(error) = answered {
                log::error!("terminal {pid}: herdr shows no pane: {error:#}");
            }
        })
        .detach();
    }
}
