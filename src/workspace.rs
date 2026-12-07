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
mod render;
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
