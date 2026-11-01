use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use ely_gpui_component::{
    buttons::{ButtonVariant, IconButton, SegmentedControl},
    menus::{ContextMenu, Menu},
    primitives::{FocusScope, IconName},
    shell::{ColumnShell, ResizeBorder, ShellColumn},
    theme::{ActiveTheme, ControlSize, Theme},
    typography::Caption,
};
use gpui::{
    Action, App, AppContext, Context, Entity, FocusHandle, Hsla, InteractiveElement, IntoElement,
    KeyBinding, ParentElement, Pixels, Point, Render, StatefulInteractiveElement, StyleRefinement,
    Styled, Subscription, Task, Window, actions, black, div, prelude::FluentBuilder,
};

use crate::{
    blur::Blur,
    files::Files,
    git::panel::{Acted, GitPanel},
    menus,
    sessions::{
        Session,
        groups::Folded,
        row::{self, Renaming},
    },
    settings::{PanelTab, Settings, SettingsStore, window::OpenSettings},
    wallpaper::{self, Wallpaper},
};

mod column;
mod events;
pub(crate) mod kept;
mod quit;
mod sessions;
pub(crate) mod sigil;
mod ticking;
mod widths;

use column::column_toggle;
use widths::{Dragged, Side};

actions!(
    elyterminal,
    [
        ToggleSessions,
        TogglePanel,
        NewSession,
        CloseSession,
        NextSession,
        PreviousSession,
        LastSession
    ]
);

/// Shows the session at this place, from 0; past the last one, the key goes on to the program.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = elyterminal, no_json)]
pub struct SelectSession(pub usize);

/// The key context of the main window's content.
pub const CONTEXT: &str = "Workspace";

/// The window's title while the program names none.
pub const TITLE: &str = "ELYTerminal";

/// Ghostty's keys: Cmd on macOS; off it, Ctrl-Shift for keys a terminal takes, Alt for digits.
pub fn bind_keys(cx: &mut App) {
    let (sessions, panel, new, close, digit) = if cfg!(target_os = "macos") {
        ("cmd-b", "cmd-alt-b", "cmd-t", "cmd-w", "cmd")
    } else {
        (
            "ctrl-shift-b",
            "ctrl-shift-alt-b",
            "ctrl-shift-t",
            "ctrl-shift-w",
            "alt",
        )
    };
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new(sessions, ToggleSessions, context),
        KeyBinding::new(panel, TogglePanel, context),
        KeyBinding::new(new, NewSession, context),
        KeyBinding::new(close, CloseSession, context),
        KeyBinding::new("ctrl-tab", NextSession, context),
        KeyBinding::new("ctrl-shift-tab", PreviousSession, context),
        KeyBinding::new(&format!("{digit}-9"), LastSession, context),
    ]);
    cx.bind_keys(
        (1..=8).map(|n| KeyBinding::new(&format!("{digit}-{n}"), SelectSession(n - 1), context)),
    );
}

/// The main window's content: sessions, the terminal, and Git or Files, in Ely's columns.
pub struct Workspace {
    focus: FocusHandle,
    sessions: Vec<Session>,
    /// The session shown.
    active: usize,
    /// The folder a closed session ran in, so a new one may start there.
    last_closed: Option<PathBuf>,
    /// The task that keeps the shown folder once it rests.
    keeping: Option<Task<()>>,
    files: Entity<Files>,
    git: Entity<GitPanel>,
    /// What the window shows of the desktop, and the blur behind it.
    background: Blur,
    /// The terminal's background image.
    wallpaper: Wallpaper,
    /// Column widths a drag shows before the settings hold them.
    dragged: Dragged,
    /// The repositories whose session groups are folded.
    folded: Folded,
    /// The session whose menu the request opens, the request's number, and where it opens.
    menu: Option<(usize, u64, Point<Pixels>)>,
    menu_seq: u64,
    /// The session whose title a field stands in for, while it does.
    rename: Option<Renaming>,
    /// True while the quit confirmation is showing, so a press quits.
    quit_requested: bool,
    /// Draws the window at each step of the status marks while one shown moves.
    ticking: Option<(Duration, Task<()>)>,
    _settings: Subscription,
    _acted: Subscription,
}

impl Workspace {
    /// The window's content with the sessions `started` names, the one at `active` shown.
    pub fn new(
        started: Vec<kept::Started>,
        active: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let root = kept::root(&started);
        let git = cx.new(|cx| GitPanel::new(root.clone(), window, cx));
        // A change the Git panel made shows in Files' marks too.
        let acted = cx.subscribe(&git, |this, _, _: &Acted, cx| {
            let folder = this.sessions[this.active].folder.clone();
            this.files.update(cx, |files, cx| files.show(&folder, cx));
        });
        let mut workspace = Self {
            focus: cx.focus_handle(),
            sessions: Vec::new(),
            active: 0,
            last_closed: None,
            keeping: None,
            files: cx.new(|_| Files::new(root)),
            git,
            background: Blur::new(window, SettingsStore::get(cx)),
            wallpaper: Wallpaper::new(SettingsStore::get(cx)),
            dragged: Dragged::default(),
            folded: Folded::default(),
            menu: None,
            menu_seq: 0,
            rename: None,
            quit_requested: false,
            ticking: None,
            _settings: cx.observe_global_in::<SettingsStore>(window, |this, window, cx| {
                this.background.follow(window, SettingsStore::get(cx));
                let image = SettingsStore::get(cx).background_image.clone();
                this.wallpaper.follow(window, cx, &image);
                cx.notify();
            }),
            _acted: acted,
        };
        workspace.open(started, window, cx);
        let active = active.min(workspace.sessions.len() - 1);
        workspace.select(active, window, cx);
        workspace
    }

    /// Its sessions, in their index order.
    pub fn sessions(&self) -> &[Session] {
        &self.sessions
    }

    /// Folds the sessions of the work tree at `root` under one header, or unfolds them.
    pub fn fold(&mut self, root: &Path, cx: &mut Context<Self>) {
        self.folded.toggle(root);
        let state = if self.folded.has(root) {
            "folded"
        } else {
            "unfolded"
        };
        if self.folded.has(root) {
            for session in &mut self.sessions {
                if session
                    .summary
                    .as_ref()
                    .is_some_and(|summary| summary.root == root)
                {
                    session.hovered = false;
                }
            }
        }
        log::info!("app: {}'s sessions {state}", root.display());
        cx.notify();
    }

    /// The shown session's title, or the app's name while its program names none.
    fn title(&self, cx: &App) -> String {
        self.sessions.get(self.active).map_or_else(
            || TITLE.to_string(),
            |session| session.display_title(cx).to_string(),
        )
    }

    fn retitle(&self, window: &mut Window, cx: &App) {
        let title = self.title(cx);
        if window.window_title() != title {
            log::debug!("app: the title is {title:?}");
            window.set_window_title(&title);
        }
    }

    /// Shows or hides a side column, as the settings keep it.
    fn toggle(&mut self, flip: fn(&mut Settings), cx: &mut Context<Self>) {
        match SettingsStore::update(cx, flip) {
            Ok(()) => {
                let settings = SettingsStore::get(cx);
                if !settings.show_sessions {
                    // A row leaves the tree under the pointer; its chip goes with it.
                    for session in &mut self.sessions {
                        session.hovered = false;
                    }
                }
                let shown = |on: bool| if on { "shown" } else { "hidden" };
                log::info!(
                    "app: sessions {}, right column {}",
                    shown(settings.show_sessions),
                    shown(settings.show_panel)
                );
            }
            Err(error) => log::error!("app: the columns stay: {error:#}"),
        }
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.background.fit(window);
        self.wallpaper.settle(window, cx);
        let now = Instant::now();
        if let Some(wish) = ticking::reduced_motion()
            && cx.reduce_motion() != wish
        {
            cx.set_reduce_motion(wish);
            cx.global_mut::<Theme>().reduced_motion = wish;
        }
        let still = cx.reduce_motion() || cx.theme().reduced_motion;
        let viewport = f32::from(window.viewport_size().width);
        let settings = SettingsStore::get(cx);
        let sigil_shown = settings.show_sessions
            && sigil::shown(
                viewport,
                self.side_width(Side::Sessions, settings, true),
                self.side_width(Side::Panel, settings, settings.show_panel),
            );
        self.tick(now, sigil_shown, cx);
        wallpaper::through(window, cx);
        let settings = SettingsStore::get(cx);
        let workspace = cx.entity();
        let tip =
            |shown: bool, what: &str| format!("{} {what}", if shown { "Hide" } else { "Show" });
        // It leads the first column or ends the last.
        let left = column_toggle(
            &workspace,
            ("toggle-sessions", IconName::PanelLeft),
            tip(settings.show_sessions, "sessions"),
            |settings| settings.show_sessions = !settings.show_sessions,
        );
        let right = column_toggle(
            &workspace,
            ("toggle-panel", IconName::PanelRight),
            tip(settings.show_panel, "Git and Files"),
            |settings| settings.show_panel = !settings.show_panel,
        );
        // No menu bar off macOS: a gear opens Settings.
        let gear = (!cfg!(target_os = "macos")).then(|| {
            IconButton::new("open-settings", IconName::Settings)
                .variant(ButtonVariant::Ghost)
                .size(ControlSize::Sm)
                .tooltip("Settings")
                .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenSettings), cx))
        });
        let end = div()
            .flex()
            .items_center()
            .gap_2()
            .children(gear)
            .child(right);
        let mut shell = ColumnShell::new("workspace").glass();
        let shown = self
            .sessions
            .get(self.active)
            .map(|session| session.terminal.clone());
        let mut terminal = ShellColumn::new("terminal")
            .title(self.title(cx))
            .children(shown);
        if settings.show_sessions {
            let home = dirs::home_dir();
            let editor = settings.editor.trim();
            let editor = (!editor.is_empty()).then_some(editor);
            let list = column::list(
                column::Listing {
                    workspace: &workspace,
                    sessions: &self.sessions,
                    active: self.active,
                    home: home.as_deref(),
                    now,
                    folded: &self.folded,
                    condensed: settings.sessions_condensed,
                    editor,
                    renaming: self.rename.as_ref(),
                },
                cx,
            );
            let new = IconButton::new("new-session", IconName::Plus)
                .variant(ButtonVariant::Ghost)
                .size(ControlSize::Sm)
                .tooltip("New session")
                .on_click({
                    let workspace = workspace.clone();
                    move |_, window, cx| {
                        workspace.update(cx, |this, cx| this.new_session(window, cx))
                    }
                });
            // Narrow, the header keeps its toggle and action; the sigil needs room of its own.
            let leading = if sigil_shown {
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(sigil::sigil(
                        sigil::pulse(&self.sessions, now, cx),
                        now,
                        still,
                        cx,
                    ))
                    .child(left)
                    .into_any_element()
            } else {
                left.into_any_element()
            };
            shell = shell.column(
                self.side_column(Side::Sessions, cx)
                    .leading(leading)
                    .action(new)
                    .child(
                        div()
                            .id("sessions")
                            .size_full()
                            .overflow_y_scroll()
                            .p_2()
                            // A shade deeper than the terminal behind it, as Tellurion's sidebar sits.
                            .bg(deep_ground(cx))
                            .child(list),
                    ),
            );
        } else {
            terminal = terminal.leading(left);
        }
        if settings.show_panel {
            let tab = settings.panel;
            let chosen = match tab {
                PanelTab::Git => "git",
                PanelTab::Files => "files",
            };
            let switch = SegmentedControl::new("panel-tab", chosen)
                .segment("git", "Git", None)
                .segment("files", "Files", None)
                .size(ControlSize::Sm)
                .on_change(|value, _, cx| column::show_tab(value, cx));
            let quiet = self
                .sessions
                .get(self.active)
                .is_some_and(|session| !session.reports);
            let caption = || Caption::new("This shell reports no folder.").px_3().pt_2();
            // Hidden, not dropped, so each keeps its state.
            let body = |on: bool| {
                div()
                    .flex_1()
                    .min_h_0()
                    .p_2()
                    .when(!on, |body| body.hidden())
            };
            // Git's list draws every row, so terminal output must not redraw it.
            let fill = || StyleRefinement::default().size_full();
            shell = shell.column(terminal).column(
                self.side_column(Side::Panel, cx)
                    .action(end)
                    // Below the title bar, clear of the window buttons.
                    .child(div().flex().justify_center().px_2().pt_2().child(switch))
                    .children(quiet.then(caption))
                    .child(body(tab == PanelTab::Git).child(self.git.clone().cached(fill())))
                    .child(body(tab == PanelTab::Files).child(self.files.clone())),
            );
        } else {
            shell = shell.column(terminal.action(end));
        }
        let menu = match self
            .menu
            .and_then(|(pid, _, _)| Some((pid, self.index_of(pid, cx)?)))
        {
            Some((pid, index)) => row::menu(
                &workspace,
                pid,
                &self.sessions[index],
                self.sessions.len(),
                self.movable(index, -1),
                self.movable(index, 1),
            ),
            None => Menu::new(),
        };
        let request = self.menu.map(|(_, seq, at)| (seq, at));
        let dark = cx.theme().is_dark();
        // The image lies under every column, clipped to the window, behind the grid's text too.
        let shell = div()
            .relative()
            .size_full()
            .overflow_hidden()
            .children(self.wallpaper.element(settings, dark))
            .child(shell);
        // The context sits above the focus root, so its keys work wherever focus is.
        div()
            .size_full()
            .key_context(CONTEXT)
            .map(menus::window_actions)
            .on_action(cx.listener(|this, _: &ToggleSessions, _, cx| {
                this.toggle(
                    |settings| settings.show_sessions = !settings.show_sessions,
                    cx,
                )
            }))
            .on_action(cx.listener(|this, _: &TogglePanel, _, cx| {
                this.toggle(|settings| settings.show_panel = !settings.show_panel, cx)
            }))
            .on_action(cx.listener(|this, _: &NewSession, window, cx| this.new_session(window, cx)))
            .on_action(
                cx.listener(|this, _: &CloseSession, window, cx| {
                    this.close(this.active, window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &NextSession, window, cx| this.step(true, window, cx)))
            .on_action(
                cx.listener(|this, _: &PreviousSession, window, cx| this.step(false, window, cx)),
            )
            .on_action(cx.listener(|this, _: &LastSession, window, cx| {
                this.select(this.sessions.len().saturating_sub(1), window, cx)
            }))
            .on_action(cx.listener(|this, select: &SelectSession, window, cx| {
                if select.0 < this.sessions.len() {
                    this.select(select.0, window, cx);
                } else {
                    cx.propagate();
                }
            }))
            .when(self.quit_requested, |root| {
                root.on_key_down(cx.listener(Self::quit_on_enter))
            })
            .children(self.quit_dialog(cx))
            .child(
                ResizeBorder::new()
                    .when(self.background.see_through(), ResizeBorder::glass)
                    .child(
                        FocusScope::new(&self.focus).root().size_full().child(
                            ContextMenu::new("session-menu", menu)
                                .manual(request)
                                .size_full()
                                .child(shell),
                        ),
                    ),
            )
    }
}

/// The sessions column's ground, a shade deeper than the terminal's, as Tellurion's sidebar wears.
fn deep_ground(cx: &App) -> Hsla {
    let shade = if cx.theme().is_dark() { 0.18 } else { 0.05 };
    black().opacity(shade)
}
