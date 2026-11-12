//! A workspace's sessions: opening one, showing it, closing it, ordering them, and renaming one.

use std::time::Instant;

use ely_gpui_component::forms::{InputEvent, TextInput};
use gpui::{App, AppContext as _, Context, Focusable as _, Pixels, Point, Task, Window};

use super::Workspace;
use crate::{
    sessions::{Accent, Session, after_close, groups, row::Renaming},
    settings::{SettingsStore, StartIn},
    term::{
        Events, Launch, Pty, TerminalView, config,
        shell::{ShellIntegration, launch},
        spawn,
    },
};

impl Workspace {
    /// Adds a session of `pty`, `events` and `launch`, with no title.
    pub(super) fn add(
        &mut self,
        pty: Pty,
        events: Events,
        launch: Launch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let session = self.session_of(pty, events, launch, window, cx);
        self.sessions.push(session);
        self.read_summary(self.sessions.len() - 1, cx);
    }

    /// Builds a session of `pty`, `events` and `launch`, with no title, without listing it.
    pub(super) fn session_of(
        &mut self,
        pty: Pty,
        events: Events,
        launch: Launch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Session {
        let terminal = cx.new(|cx| TerminalView::new(pty, events, window, cx));
        let id = terminal.entity_id();
        let events = cx.subscribe_in(&terminal, window, move |this, _, event, window, cx| {
            this.session_event(id, event, window, cx)
        });
        let pid = terminal.read(cx).pid();
        log::info!("app: session {pid} opens in {}", launch.cwd.display());
        Session {
            terminal,
            title: String::new(),
            custom: None,
            folder: launch.cwd,
            reports: launch.reports,
            bell: false,
            unseen: false,
            unseen_at: Instant::now(),
            waiting: false,
            accent: None,
            pinned: false,
            hovered: false,
            look: None,
            mood: None,
            opened: Instant::now(),
            summary: None,
            files: None,
            reading: Task::ready(()),
            _events: events,
        }
    }

    /// A session of the shell the settings name, in home or the shown session's folder.
    pub(super) fn new_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(home) = dirs::home_dir() else {
            log::error!("app: no home folder, so no new session");
            return;
        };
        let settings = SettingsStore::get(cx);
        let folder = match settings.start_in {
            StartIn::Home => home,
            StartIn::Session => self
                .sessions
                .get(self.active)
                .map_or(home, |session| session.folder.clone()),
            StartIn::Closed => self.last_closed.clone().unwrap_or(home),
            StartIn::Last => settings.kept_folder(&home),
        };
        let started = launch(&settings.shell, folder, &cx.global::<ShellIntegration>().0)
            .and_then(|launch| Ok((spawn(&launch, (80, 24), (8, 16), config(settings))?, launch)));
        match started {
            Ok(((pty, events), launch)) => {
                self.add(pty, events, launch, window, cx);
                self.select(self.sessions.len() - 1, window, cx);
                self.save_sessions(cx);
            }
            Err(error) => log::error!("app: no new session: {error:#}"),
        }
    }

    /// Shows session `index`, clears its bell, its waiting mark and its unseen dot, and gives its terminal the keys.
    pub(crate) fn select(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.sessions.len() {
            return;
        }
        if self.rename.is_some() {
            self.finish_rename(true, false, window, cx);
        }
        if index != self.active
            && let Some(hidden) = self.sessions.get(self.active)
        {
            hidden.terminal.update(cx, |view, cx| {
                view.let_go(cx);
                view.set_front(false);
            });
        }
        let session = &mut self.sessions[index];
        session.bell = false;
        session.waiting = false;
        session.unseen = false;
        session.terminal.update(cx, |view, _| view.set_front(true));
        window.focus(&session.terminal.focus_handle(cx), cx);
        let folder = session.folder.clone();
        self.files.update(cx, |files, cx| files.show(&folder, cx));
        self.git.update(cx, |git, cx| git.show(&folder, cx));
        // Choosing a session closes the quick terminal's panel, which would otherwise keep the top of the window.
        self.quick_open = false;
        let terminal = self.sessions[index].terminal.clone();
        let id = terminal.entity_id();
        self.blocks
            .update(cx, |blocks, cx| blocks.show(id, terminal, cx));
        self.review
            .update(cx, |review, cx| review.show(&folder, cx));
        self.active = index;
        let pid = self.sessions[index].terminal.read(cx).pid() as usize;
        self.folded.unfold(self.sessions[index].worktree());
        self.remember(index, pid);
        self.menu = None;
        self.keep_sessions(cx);
        log::debug!("app: session {} shown", index + 1);
        self.retitle(window, cx);
        cx.notify();
    }

    /// Closes session `index`; its program hangs up. The last one closes the window.
    pub(crate) fn close(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.sessions.len() {
            return;
        }
        if self.rename.is_some() {
            self.finish_rename(true, false, window, cx);
        }
        let session = self.sessions.remove(index);
        let pid = session.terminal.read(cx).pid() as usize;
        self.last_closed = Some(session.folder.clone());
        self.shown.retain(|_, shown| *shown != pid);
        log::info!("app: session {pid} closes");
        self.menu = None;
        if self.sessions.is_empty() {
            log::info!("app: no session left; the window closes");
            self.save_sessions(cx);
            window.remove_window();
            return;
        }
        let shown = index == self.active;
        self.active = after_close(self.active, index, self.sessions.len());
        self.save_sessions(cx);
        if shown {
            self.select(self.active, window, cx);
        } else {
            cx.notify();
        }
    }

    /// Shows the next session, or the one before, round the ends.
    pub(super) fn step(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        // The column's order, which a work tree's rows keep together, not the array's.
        let order = groups::flattened(&self.keys());
        let Some(place) = order.iter().position(|&index| index == self.active) else {
            return;
        };
        let count = order.len();
        let by = if forward { 1 } else { count - 1 };
        self.select(order[(place + by) % count], window, cx);
    }

    /// The line session `pid` stands on now.
    pub(super) fn index_of(&self, pid: usize, cx: &App) -> Option<usize> {
        self.sessions
            .iter()
            .position(|session| session.terminal.read(cx).pid() as usize == pid)
    }

    /// What its sessions group by: the work tree each stands in, and its branch.
    pub(super) fn keys(&self) -> Vec<groups::Key<'_>> {
        self.sessions.iter().map(groups::Key::from).collect()
    }

    /// Whether the line session `index` stands on has a line `by` steps away in its own block.
    pub(super) fn movable(&self, index: usize, by: isize) -> bool {
        groups::neighbour(&self.keys(), index, by).is_some()
    }

    /// Moves session `pid` one line up or down among the lines of its own block.
    pub(crate) fn move_session(
        &mut self,
        pid: usize,
        by: isize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.index_of(pid, cx) else {
            return;
        };
        let Some(target) = groups::neighbour(&self.keys(), index, by) else {
            return;
        };
        if self.rename.is_some() {
            self.finish_rename(true, false, window, cx);
        }
        let other = self.sessions[target].terminal.read(cx).pid();
        self.sessions.swap(index, target);
        // A swap across the pinned edge breaks the pinned-first order: re-partition to restore it.
        if self.sessions[index].pinned != self.sessions[target].pinned {
            let active_pid = self.sessions[self.active].terminal.read(cx).pid() as usize;
            self.reorder_pinned();
            self.active = self.index_of(active_pid, cx).unwrap_or(self.active);
        }
        if self.active == index {
            self.active = target;
        } else if self.active == target {
            self.active = index;
        }
        self.menu = None;
        log::info!("app: session {pid} swaps with session {other}");
        self.save_sessions(cx);
        cx.notify();
    }

    /// Closes every session but `pid`, which stays shown.
    pub(crate) fn close_others(&mut self, pid: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.index_of(pid, cx) else {
            return;
        };
        if self.sessions.len() <= 1 {
            return;
        }
        if self.rename.is_some() {
            self.finish_rename(true, false, window, cx);
        }
        let keep = self.sessions.remove(index);
        let closed: Vec<u32> = self
            .sessions
            .iter()
            .map(|session| session.terminal.read(cx).pid())
            .collect();
        self.sessions.clear();
        self.sessions.push(keep);
        self.active = 0;
        self.menu = None;
        log::info!("app: {} sessions close; session {pid} stays", closed.len());
        // A work tree's memory goes with the session that held it.
        self.shown
            .retain(|_, shown| !closed.iter().any(|closed| *closed as usize == *shown));
        self.select(0, window, cx);
        self.save_sessions(cx);
    }

    /// Closes session `pid`, as its menu asks.
    pub(crate) fn close_pid(&mut self, pid: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.index_of(pid, cx) {
            self.close(index, window, cx);
        }
    }

    /// Opens session `pid`'s menu at `at`.
    pub(crate) fn open_menu(&mut self, pid: usize, at: Point<Pixels>, cx: &mut Context<Self>) {
        if self.index_of(pid, cx).is_none() {
            return;
        }
        self.menu_seq += 1;
        self.menu = Some((pid, self.menu_seq, at));
        cx.notify();
    }

    /// Opens a field on session `pid`'s title, all of it selected.
    pub(crate) fn begin_rename(&mut self, pid: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.index_of(pid, cx) else {
            return;
        };
        if self.rename.is_some() {
            self.finish_rename(true, false, window, cx);
        }
        let session = &mut self.sessions[index];
        session.hovered = false;
        // A program that names no title leaves the field empty rather than lending it the app's name.
        let title = session
            .custom
            .clone()
            .unwrap_or_else(|| session.title.clone());
        let field = cx.new(|cx| {
            let mut input = TextInput::new(window, cx).placeholder("Session title");
            let all = title.len();
            input.set_text(title, cx);
            input.select(0..all, cx);
            input
        });
        let handle = field.focus_handle(cx);
        window.focus(&handle, cx);
        let events = cx.subscribe_in(
            &field,
            window,
            move |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Submit | InputEvent::Blur) {
                    // A blur means something else already has the keys: a menu opening.
                    this.finish_rename(true, matches!(event, InputEvent::Submit), window, cx);
                }
            },
        );
        log::info!("app: session {pid} renames");
        self.rename = Some(Renaming {
            pid,
            field,
            _events: events,
        });
        self.menu = None;
        cx.notify();
    }

    /// Ends a rename, keeping the typed title unless `keep` is false, and gives the terminal its keys again when `refocus`.
    pub(crate) fn finish_rename(
        &mut self,
        keep: bool,
        refocus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(Renaming {
            pid,
            field,
            _events,
        }) = self.rename.take()
        else {
            return;
        };
        let text = keep
            .then(|| field.read(cx).text().trim().to_string())
            .filter(|text| !text.is_empty());
        drop(_events);
        drop(field);
        let index = self.index_of(pid, cx);
        if let Some(index) = index {
            if keep {
                self.sessions[index].custom = text;
                match &self.sessions[index].custom {
                    Some(title) => log::info!("app: session {pid} is {title:?}"),
                    None => log::info!("app: session {pid} keeps its program's title"),
                }
                self.save_sessions(cx);
            } else {
                log::info!("app: session {pid} keeps its title");
            }
        }
        if refocus && let Some(session) = self.sessions.get(self.active) {
            let handle = session.terminal.focus_handle(cx);
            window.focus(&handle, cx);
        }
        if index.is_some_and(|index| index == self.active) {
            self.retitle(window, cx);
        }
        cx.notify();
    }

    /// Notes the pointer over session `pid`'s row, which shows its chip.
    pub(crate) fn pointed(&mut self, pid: usize, over: bool, cx: &mut Context<Self>) {
        let Some(index) = self.index_of(pid, cx) else {
            return;
        };
        if self.sessions[index].hovered == over {
            return;
        }
        self.sessions[index].hovered = over;
        cx.notify();
    }

    /// Pins session `pid` to the top, or unpins it, reordering so pinned sessions float first.
    pub(crate) fn pin(
        &mut self,
        pid: usize,
        pin: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.index_of(pid, cx) else {
            return;
        };
        if self.sessions[index].pinned == pin {
            return;
        }
        if self.rename.is_some() {
            self.finish_rename(true, false, window, cx);
        }
        // The active session's terminal, to re-find it after the reorder.
        let active_pid = self.sessions[self.active].terminal.read(cx).pid() as usize;
        self.sessions[index].pinned = pin;
        // A stable partition: pinned first, each group's order kept, so grouping and the digits hold.
        self.reorder_pinned();
        self.active = self.index_of(active_pid, cx).unwrap_or(self.active);
        self.menu = None;
        log::info!("app: session {pid} {}", if pin { "pins" } else { "unpins" });
        self.save_sessions(cx);
        cx.notify();
    }

    /// Reorders `sessions` so pinned float first, each group's relative order kept.
    fn reorder_pinned(&mut self) {
        let pinned: Vec<bool> = self.sessions.iter().map(|s| s.pinned).collect();
        let mut order = partition_pinned(&pinned);
        if (0..order.len()).all(|at| order[at] == at) {
            return;
        }
        // Permute in place along the cycles of `order`, by swaps alone: no clone, no Default.
        for start in 0..order.len() {
            let mut at = start;
            while order[at] != at {
                let next = order[at];
                self.sessions.swap(at, next);
                order[at] = at;
                at = next;
            }
        }
    }

    /// Gives session `pid`'s row a colour, or takes it away.
    pub(crate) fn wear(&mut self, pid: usize, accent: Option<Accent>, cx: &mut Context<Self>) {
        let Some(index) = self.index_of(pid, cx) else {
            return;
        };
        self.menu = None;
        if self.sessions[index].accent == accent {
            return;
        }
        self.sessions[index].accent = accent;
        match accent {
            Some(accent) => log::info!("app: session {pid} wears {}", accent.name()),
            None => log::info!("app: session {pid} wears no colour"),
        }
        self.save_sessions(cx);
        cx.notify();
    }
}

/// The order of `sessions` once pinned ones float first, each group's relative order kept.
fn partition_pinned(pinned: &[bool]) -> Vec<usize> {
    let mut order: Vec<usize> = Vec::with_capacity(pinned.len());
    order.extend(
        pinned
            .iter()
            .enumerate()
            .filter(|(_, p)| **p)
            .map(|(i, _)| i),
    );
    order.extend(
        pinned
            .iter()
            .enumerate()
            .filter(|(_, p)| !**p)
            .map(|(i, _)| i),
    );
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_float_first_and_order_stays() {
        let pinned = [false, true, false, true];
        assert_eq!(partition_pinned(&pinned), vec![1, 3, 0, 2]);
    }

    #[test]
    fn no_pinned_is_a_noop_order() {
        assert_eq!(partition_pinned(&[false, false]), vec![0, 1]);
    }

    #[test]
    fn a_swap_across_the_pinned_edge_restores_order() {
        // Pinned and unpinned swapped would break the invariant; re-partitioning fixes it.
        let mut pinned = [true, false];
        pinned.swap(0, 1);
        assert_eq!(partition_pinned(&pinned), vec![1, 0]);
    }
}
