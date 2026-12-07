use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use ely_gpui_component::{
    menus::{ContextMenu, Menu},
    primitives::{FocusScope, IconName},
    shell::{ColumnShell, ResizeBorder, ShellColumn},
    theme::{ActiveTheme, Theme},
};
use gpui::{
    Action, AppContext, Context, Entity, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Pixels, Point, Render, StatefulInteractiveElement, Styled, Subscription, Task,
    Window, actions, div, prelude::FluentBuilder,
};

use crate::{
    blocks::{Blocks, BlocksEvent},
    blur::Blur,
    environment::EnvironmentPanel,
    files::Files,
    git::panel::{Acted, GitPanel},
    launcher::{Launcher, OpenFolder},
    memory::Memory,
    menus,
    palette::{Palette, ShowSession, TogglePalette},
    ports::Ports,
    review::Review,
    sessions::{
        Session,
        groups::Folded,
        row::{self, Renaming},
    },
    settings::SettingsStore,
    wallpaper::{self, Wallpaper},
    worktree::{NewWorktree, Worktree, WorktreeEvent},
};

mod asks;
mod blocks;
mod column;
mod events;
mod focus;
mod herdr;
pub(crate) mod kept;
mod keys;
mod mission;
mod open;
mod palette;
mod park;
mod peek;
mod quick;
mod quit;
mod sessions;
pub(crate) mod sigil;
mod ticking;
mod title;
mod trees;
mod widths;
mod worktree;

use column::column_toggle;
pub use keys::bind_keys;
use widths::{Dragged, Side};

actions!(
    terminai,
    [
        ToggleSessions,
        TogglePanel,
        NewSession,
        CloseSession,
        NextSession,
        PreviousSession,
        LastSession,
        ToggleMission,
        CloseMission,
        NextWaiting,
        ToggleQuick,
        NextWorktree,
        PreviousWorktree
    ]
);

/// Shows the session at this place of the shown work tree, from 0; a work tree with no such place keeps the one it shows.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = terminai, no_json)]
pub struct SelectSession(pub usize);

/// Shows the work tree at this place of the column's order, from 0.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = terminai, no_json)]
pub struct SelectWorktree(pub usize);

/// The key context of the main window's content.
pub const CONTEXT: &str = "Workspace";

/// The window's title while the program names none.
pub const TITLE: &str = "TermiNai";

/// The main window's content: sessions, the terminal, and Git or Files, in Ely's columns.
pub struct Workspace {
    focus: FocusHandle,
    sessions: Vec<Session>,
    /// The session shown.
    active: usize,
    /// The session each work tree showed last, by its pid, so a work tree comes back to it.
    shown: HashMap<PathBuf, usize>,
    /// The folder a closed session ran in, so a new one may start there.
    last_closed: Option<PathBuf>,
    /// The task that keeps the shown folder once it rests.
    keeping: Option<Task<()>>,
    files: Entity<Files>,
    git: Entity<GitPanel>,
    palette: Entity<Palette>,
    /// The overlay that opens a session where the owner says.
    launcher: Entity<Launcher>,
    /// The overlay that makes a work tree.
    worktree: Entity<Worktree>,
    blocks: Entity<Blocks>,
    /// What of the user's is listening.
    ports: Entity<Ports>,
    /// The checkpoints of every agent turn, and what changed since.
    review: Entity<Review>,
    /// What the agents remember about the shown folder.
    memory: Entity<Memory>,
    /// What the shown folder sets up.
    environment: Entity<EnvironmentPanel>,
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
    /// The command block whose menu is open, the request's number, and where it opens.
    block_menu: Option<(u64, crate::term::Block, u64, Point<Pixels>)>,
    block_seq: u64,
    /// The session whose title a field stands in for, while it does.
    rename: Option<Renaming>,
    /// True while the quit confirmation is showing, so a press quits.
    quit_requested: bool,
    /// Mission Control shows over the window, which the key toggles, and holds the keys while it does.
    mission: bool,
    mission_focus: FocusHandle,
    /// The sessions taken out of the column, their programs still running.
    parked: Vec<Session>,
    /// The session a peek shows, and what redraws it, while one stands.
    peeked: Option<peek::Peeked>,
    /// The peek's own focus, so Escape closes it and the program behind hears nothing.
    peek_focus: FocusHandle,
    /// The quick terminal's own session, which no column lists, and whether it shows.
    quick: Option<Session>,
    quick_open: bool,
    /// Draws the window at each step of the status marks while one shown moves.
    ticking: Option<(Duration, Task<()>)>,
    _settings: Subscription,
    _acted: Subscription,
    _launched: Subscription,
    _blocks: Subscription,
    _worktree: Subscription,
    worktree_task: Option<Task<()>>,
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
        let palette = cx.new(|cx| Palette::new(window, cx));
        let launcher = cx.new(|cx| Launcher::new(window, cx));
        let blocks = cx.new(|cx| Blocks::new(window, cx));
        let worktree = cx.new(|cx| Worktree::new(window, cx));
        let made = cx.subscribe_in(
            &worktree,
            window,
            |this, _, event: &WorktreeEvent, window, cx| {
                let WorktreeEvent::Create {
                    root,
                    branch,
                    folder,
                } = event;
                this.make_worktree(root.clone(), branch.clone(), folder.clone(), window, cx);
            },
        );
        let blocks_menu = cx.subscribe(&blocks, |this, _, event: &BlocksEvent, cx| {
            let BlocksEvent::Menu { session, block, at } = event;
            this.block_seq += 1;
            this.block_menu = Some((*session, block.clone(), this.block_seq, *at));
            cx.notify();
        });
        let launched = Self::watch(&launcher, window, cx);
        // A change the Git panel made shows in Files' marks too.
        let acted = cx.subscribe(&git, |this, _, _: &Acted, cx| {
            let folder = this.sessions[this.active].folder.clone();
            this.files.update(cx, |files, cx| files.show(&folder, cx));
        });
        let mut workspace = Self {
            focus: cx.focus_handle(),
            sessions: Vec::new(),
            active: 0,
            shown: HashMap::new(),
            last_closed: None,
            keeping: None,
            files: cx.new(|_| Files::new(root)),
            git,
            palette,
            launcher,
            blocks,
            worktree,
            ports: cx.new(|cx| Ports::new(window, cx)),
            review: cx.new(|_| Review::default()),
            memory: cx.new(|_| Memory::default()),
            environment: cx.new(|_| EnvironmentPanel::default()),
            background: Blur::new(window, SettingsStore::get(cx)),
            wallpaper: Wallpaper::new(SettingsStore::get(cx)),
            dragged: Dragged::default(),
            folded: Folded::default(),
            menu: None,
            menu_seq: 0,
            block_menu: None,
            block_seq: 0,
            rename: None,
            quit_requested: false,
            mission: false,
            mission_focus: cx.focus_handle(),
            parked: Vec::new(),
            peeked: None,
            peek_focus: cx.focus_handle(),
            quick: None,
            quick_open: false,
            ticking: None,
            _settings: cx.observe_global_in::<SettingsStore>(window, |this, window, cx| {
                this.background.follow(window, SettingsStore::get(cx));
                let image = SettingsStore::get(cx).background_image.clone();
                this.wallpaper.follow(window, cx, &image);
                cx.notify();
            }),
            _acted: acted,
            _launched: launched,
            _blocks: blocks_menu,
            _worktree: made,
            worktree_task: None,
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
                if session.worktree() == root {
                    session.hovered = false;
                }
            }
        }
        log::info!("app: {}'s sessions {state}", root.display());
        cx.notify();
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::ui::apply(window, cx);
        self.forget_closed_peek(cx);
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
        let end = column::header_end(right);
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
            let new = column::sessions_actions(&workspace);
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
                            .bg(column::deep_ground(cx))
                            .child(list),
                    ),
            );
        } else {
            terminal = terminal.leading(left);
        }
        if settings.show_panel {
            shell = shell.column(terminal).column(
                self.side_column(Side::Panel, cx)
                    .action(end)
                    // Below the title bar, clear of the window buttons.
                    .children(column::panel_body(self, settings.panel)),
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
                herdr::shown(&self.sessions[index].terminal, cx),
            ),
            None => Menu::new(),
        };
        let request = self.menu.map(|(_, seq, at)| (seq, at));
        let (block_request, block_choices) = self.block_choices(cx);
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
            .on_action(
                cx.listener(|this, _: &LastSession, window, cx| this.select_last(window, cx)),
            )
            .on_action(cx.listener(|this, select: &SelectSession, window, cx| {
                this.select_slot(select.0, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &NextWorktree, window, cx| this.step_worktree(1, window, cx)),
            )
            .on_action(cx.listener(|this, _: &PreviousWorktree, window, cx| {
                this.step_worktree(-1, window, cx)
            }))
            .on_action(cx.listener(|this, tree: &SelectWorktree, window, cx| {
                this.select_worktree(tree.0, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &TogglePalette, window, cx| this.open_palette(window, cx)),
            )
            .on_action(cx.listener(|this, shown: &ShowSession, window, cx| {
                this.show_session(shown.0, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &NextWaiting, window, cx| this.next_waiting(window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &OpenFolder, window, cx| this.open_launcher(window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &NewWorktree, window, cx| this.open_worktree(window, cx)),
            )
            .on_action(cx.listener(|this, _: &ToggleQuick, w, cx| this.toggle_quick(w, cx)))
            .on_action(cx.listener(|this, _: &ToggleMission, w, cx| this.toggle_mission(w, cx)))
            .on_action(cx.listener(|this, _: &CloseMission, w, cx| this.close_mission(w, cx)))
            .when(self.quit_requested, |root| {
                root.on_key_down(cx.listener(Self::quit_on_enter))
            })
            .children(self.quit_dialog(cx))
            .child(
                ResizeBorder::new()
                    .when(self.background.see_through(), ResizeBorder::glass)
                    .child(
                        FocusScope::new(&self.focus).root().size_full().child(
                            ContextMenu::new("block-menu", block_choices)
                                .manual(block_request)
                                .size_full()
                                .child(
                                    ContextMenu::new("session-menu", menu)
                                        .manual(request)
                                        .size_full()
                                        .child(shell),
                                ),
                        ),
                    ),
            )
            .children(self.overlays(cx))
            .child(self.launcher.clone())
            .child(self.worktree.clone())
            .child(self.palette.clone())
    }
}
