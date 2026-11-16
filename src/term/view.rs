use std::{
    collections::HashSet,
    path::PathBuf,
    process::ExitStatus,
    rc::Rc,
    time::{Duration, Instant},
};

use alacritty_terminal::{event::Event, grid::Dimensions, term::TermMode, vte::ansi::CursorShape};
use ely_gpui_component::{
    forms::{Copy, Paste, SelectAll},
    theme::ActiveTheme,
};
use futures::StreamExt;
use gpui::{
    Bounds, Context, EventEmitter, ExternalPaths, FocusHandle, Focusable, IntoElement, MouseButton,
    ParentElement, Pixels, Render, Styled, Subscription, Task, Window, div, prelude::*, px,
};

use super::{
    Block,
    agent::Agent,
    click,
    find::Finder,
    fonts::look,
    frame::{Frame, frame, frame_into},
    graphics::{self, Graphics},
    ink::Ink,
    input::{self, Find, Held, NextPrompt, PreviousPrompt},
    marks::Mark,
    paint,
    pointer::Pointer,
    pty::{Events, Pty, PtyEvent, config, fit},
    reports::Notices,
    scrollbar::{self, Span},
    status::{Records, State},
    tap::{self, Flags},
    zoom,
};
mod blink;
pub(crate) mod clipboard;
mod consent;
mod paste;
mod presence;
mod sync;

use crate::{settings::SettingsStore, themes, wallpaper};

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
    Exited(ExitStatus),
}

/// A program on a pseudo-terminal, drawn cell by cell in the theme and font the settings choose.
pub struct TerminalView {
    pub(super) pty: Pty,
    pub(super) focus: FocusHandle,
    /// Text an input method is composing, drawn at the cursor.
    pub(super) marked: Option<String>,
    /// A grid a program asked the window to take, applied at the next frame.
    pub(super) resize_to: Option<(u16, u16)>,
    /// The cursor's cell in the window, from the last layout.
    pub(super) caret: Bounds<Pixels>,
    pub(super) pointer: Pointer,
    /// The private modes a program set, as the tap follows it: its mouse, Backspace and whether it hears when the view hides.
    pub(super) modes: Flags,
    /// herdr's client leads the session, so herdr opens its panes' links.
    pub(crate) herdr: bool,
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
            agent: None,
            report_group: None,
            report_app: None,
            held: HashSet::new(),
            finder: None,
            size,
            reports: 0,
            records: Records::default(),
            graphics: Graphics::default(),
            ended: None,
            ran: false,
            shell: click::Shell::Busy,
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
    pub fn records(&self) -> &Records {
        &self.records
    }

    /// The status its shell's last command ended with.
    pub fn ended(&self) -> Option<i32> {
        self.ended
    }

    /// Whether it is the session shown: one shown in an active window posts no notification.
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

    /// Asks the window to take the grid a program named, when the settings allow it and the window
    /// owns its size; the window manager owns it while the window is full screen or maximized.
    fn resize_window(
        &mut self,
        rows: u16,
        columns: u16,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let settings = crate::settings::SettingsStore::get(cx);
        if !settings.window_resize {
            log::debug!(
                "terminal {}: a program asked for {columns} by {rows} cells, and the settings say no",
                self.pty.pid
            );
            return;
        }
        // Full screen and maximized are gpui's own answers; a window that fills the display is
        // tiled or snapped, and its size is the window manager's too.
        let fills = window
            .display(cx)
            .is_some_and(|display| display.visible_bounds().size == window.bounds().size);
        if window.is_fullscreen() || window.is_maximized() || fills {
            log::debug!(
                "terminal {}: a program asked for {columns} by {rows} cells while the window manager owns the size",
                self.pty.pid
            );
            return;
        }
        let (cell_w, cell_h) = (f32::from(self.cell.0), f32::from(self.cell.1));
        // The grid is the terminal column, and the window holds the side columns beside it.
        let sides = if settings.show_sessions {
            settings.sessions_width
        } else {
            0.0
        } + if settings.show_panel {
            settings.panel_width
        } else {
            0.0
        };
        let width = f32::from(columns) * cell_w + 2.0 * settings.padding_x + sides;
        let height = f32::from(rows) * cell_h + 2.0 * settings.padding_y;
        log::info!(
            "terminal {}: a program asks for {columns} by {rows} cells, the window taking {width} by {height}",
            self.pty.pid
        );
        window.resize(gpui::size(px(width), px(height)));
    }

    /// Fits the grid to `columns` by `lines`; true when the size changed.
    pub(super) fn fit(&mut self, columns: usize, lines: usize, cx: &mut Context<Self>) -> bool {
        let fitted = fit(columns, lines, self.cell);
        let size = (usize::from(fitted.num_cols), usize::from(fitted.num_lines));
        if size == self.size {
            return false;
        }
        self.size = size;
        self.pty.resize(size, self.cell);
        log::debug!("terminal {}: {} by {}", self.pty.pid, size.0, size.1);
        self.search(false, cx);
        true
    }

    fn handle(&mut self, events: Vec<PtyEvent>, cx: &mut Context<Self>) {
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
                let rgb = Ink::new(&theme, term.colors()).query(index, term.colors());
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

impl Render for TerminalView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((rows, columns)) = self.resize_to.take() {
            self.resize_window(rows, columns, window, cx);
        }
        // The settings' values render needs, copied out so cx may be borrowed mutably below.
        let settings = SettingsStore::get(cx);
        let theme = themes::active(settings, window.appearance(), cx);
        let padding = (settings.padding_x, settings.padding_y);
        let term = self.pty.term.lock();
        let ink = Ink::new(&theme, term.colors());
        let lit = self.finder.as_ref().map_or_else(Vec::new, |finder| {
            finder.lit(&term, cx.theme().colors.warning)
        });
        // A batch of updates holds the last complete frame, mode 2026, until the program ends it.
        let shown = match (self.batching.is_some(), self.last_frame.take()) {
            (true, Some(held)) => held,
            (_, buffered) => buffered
                .and_then(|frame| Rc::try_unwrap(frame).ok())
                .map(|mut frame| {
                    frame_into(&term, &ink, &lit, &mut frame);
                    Rc::new(frame)
                })
                .unwrap_or_else(|| Rc::new(frame(&term, &ink, &lit))),
        };
        self.last_frame = Some(shown.clone());
        let blinks = term.cursor_style().blinking;
        let span = Span::of(&term);
        drop(term);
        let focused = self.focus.is_focused(window) && window.is_window_active();
        self.blinking = focused && blinks;
        if !self.blinking {
            self.shown = true;
        }
        let cursor = shown
            .cursor
            .clone()
            .and_then(|cursor| match (focused, self.shown) {
                (false, _) => Some((cursor, CursorShape::HollowBlock)),
                (true, false) => None,
                (true, true) => {
                    let shape = cursor.shape;
                    Some((cursor, shape))
                }
            });
        let root = div()
            .id(("terminal", cx.entity_id()))
            .key_context(input::CONTEXT)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
            .on_key_up(cx.listener(Self::key_up))
            .on_action(cx.listener(|view, _: &Copy, _, cx| view.copy(cx)))
            .on_action(cx.listener(|view, _: &Paste, _, cx| view.paste(cx)))
            .on_action(cx.listener(|view, _: &SelectAll, _, cx| view.select_all(cx)))
            .on_action(cx.listener(|view, _: &Find, window, cx| view.find(window, cx)))
            .on_action(
                cx.listener(|view, _: &PreviousPrompt, _, cx| view.scroll_to_prompt(true, cx)),
            )
            .on_action(cx.listener(|view, _: &NextPrompt, _, cx| view.scroll_to_prompt(false, cx)))
            .on_any_mouse_down(cx.listener(Self::mouse_down))
            .on_mouse_move(cx.listener(Self::mouse_move))
            .on_scroll_wheel(cx.listener(Self::wheel))
            .on_drop(cx.listener(|view, paths: &ExternalPaths, _, cx| view.drop_paths(paths, cx)))
            .size_full()
            .px(px(padding.0))
            .py(px(padding.1))
            // The glass grounds the theme's background; a ground the program set paints whole over a drawn image.
            .when(ink.ground, |root| {
                // Only a program's own ground asks for the image's path; an ordinary paint clones nothing.
                let (image, image_opacity, background_opacity) = {
                    let settings = SettingsStore::get(cx);
                    (
                        settings.background_image.clone(),
                        settings.background_image_opacity,
                        settings.background_opacity,
                    )
                };
                let alpha =
                    wallpaper::ground_alpha(window, cx, &image, image_opacity, background_opacity);
                root.bg(ink.bg.alpha(alpha))
            });
        let root = [MouseButton::Left, MouseButton::Middle, MouseButton::Right]
            .into_iter()
            .fold(root, |root, button| {
                root.on_mouse_up(button, cx.listener(Self::mouse_up))
                    .on_mouse_up_out(button, cx.listener(Self::mouse_up))
            });
        // The font borrows the store's strings for the call alone; the paint clones none.
        let looked = {
            let settings = SettingsStore::get(cx);
            look(
                &settings.font_family,
                &settings.font_fallbacks,
                settings.ligatures,
                settings.line_height,
                zoom::size(cx),
                &ink,
                window,
            )
        };
        let root = match looked {
            Ok(look) => {
                self.cell = (
                    f32::from(look.cell.width).round() as u16,
                    f32::from(look.cell.height).round() as u16,
                );
                let preedit = self.marked.clone();
                root.child(paint::grid(
                    cx.entity(),
                    shown,
                    cursor,
                    preedit,
                    look,
                    self.graphics.clone(),
                ))
            }
            Err(error) => {
                log::error!("terminal {}: {error:#}", self.pty.pid);
                root.text_color(ink.fg).child(format!("{error:#}"))
            }
        };
        div()
            .relative()
            .size_full()
            .child(root)
            .children(scrollbar::bar(span, window, cx))
            .children(self.paste_dialog(cx))
            .children(
                self.find_box(cx)
                    .map(|found| div().absolute().top_2().right_4().child(found)),
            )
    }
}
