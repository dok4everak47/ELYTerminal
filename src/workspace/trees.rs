//! Work trees as the column orders them, and the switch from one to another.

use std::path::{Path, PathBuf};

use gpui::{Context, Window};

use super::Workspace;
use crate::sessions::groups::{self, Group, Key};

/// The work trees the column shows, in its order: one group a work tree.
pub fn order(keys: &[Key<'_>]) -> Vec<PathBuf> {
    groups::groups(keys)
        .into_iter()
        .map(|group| group.root)
        .collect()
}

/// The work tree `by` places from `root` in `order`, wrapped at either end.
pub fn step(order: &[PathBuf], root: &Path, by: isize) -> Option<PathBuf> {
    let place = order.iter().position(|at| at == root)?;
    let count = order.len();
    order
        .get((place as isize + by).rem_euclid(count as isize) as usize)
        .cloned()
}

/// The session a work tree shows when it is switched to: the one it showed last while that still stands, else its first.
pub fn remembered(group: &Group, shown: Option<usize>, pids: &[usize]) -> Option<usize> {
    let last = shown.and_then(|pid| {
        group
            .sessions
            .iter()
            .copied()
            .find(|&index| pids.get(index) == Some(&pid))
    });
    last.or_else(|| group.sessions.first().copied())
}

impl Workspace {
    /// Notes that session `index` is what its work tree shows, under the work tree it stands in now.
    pub(super) fn remember(&mut self, index: usize, pid: usize) {
        let root = self.sessions[index].worktree().to_path_buf();
        // One entry a session: a session that moved leaves its old work tree's key with the move.
        self.shown.retain(|_, shown| *shown != pid);
        self.shown.insert(root, pid);
    }

    /// The work tree the shown session stands in.
    fn shown_worktree(&self) -> Option<PathBuf> {
        self.sessions
            .get(self.active)
            .map(|session| session.worktree().to_path_buf())
    }

    /// The shown work tree's sessions, in the column's order.
    fn shown_sessions(&self) -> Vec<usize> {
        let Some(root) = self.shown_worktree() else {
            return Vec::new();
        };
        let keys = self.keys();
        groups::groups(&keys)
            .into_iter()
            .find(|group| group.root == root)
            .map_or_else(Vec::new, |group| group.sessions)
    }

    /// Shows the `slot`th session of the shown work tree, from 0; a work tree with no such slot keeps the one it shows.
    pub(crate) fn select_slot(&mut self, slot: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.shown_sessions().get(slot).copied() else {
            return;
        };
        self.select(index, window, cx);
    }

    /// Shows the last session of the shown work tree.
    pub(crate) fn select_last(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(last) = self.shown_sessions().last().copied() else {
            return;
        };
        self.select(last, window, cx);
    }

    /// Shows the work tree `by` places on in the column's order, wrapped, at the session it showed last.
    pub(crate) fn step_worktree(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.shown_worktree() else {
            return;
        };
        let all = order(&self.keys());
        let Some(target) = step(&all, &root, by) else {
            return;
        };
        self.show_worktree(&target, window, cx);
    }

    /// Shows the work tree at `at` in the column's order, at the session it showed last.
    pub(crate) fn select_worktree(
        &mut self,
        at: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let all = order(&self.keys());
        let Some(target) = all.get(at).cloned() else {
            return;
        };
        self.show_worktree(&target, window, cx);
    }

    /// Shows the session `root` showed last, or its first, which keeps every other work tree's sessions as they stand.
    fn show_worktree(&mut self, root: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let pids: Vec<usize> = self
            .sessions
            .iter()
            .map(|session| session.terminal.read(cx).pid() as usize)
            .collect();
        let group = {
            let keys = self.keys();
            groups::groups(&keys)
                .into_iter()
                .find(|group| group.root == root)
        };
        let Some(group) = group else {
            return;
        };
        let shown = self.shown.get(root).copied();
        let Some(index) = remembered(&group, shown, &pids) else {
            return;
        };
        log::info!(
            "app: work tree {} shown at its session {}",
            root.display(),
            index + 1
        );
        self.select(index, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(root: &'static str) -> Key<'static> {
        Key {
            root: Path::new(root),
            branch: None,
        }
    }

    fn tree_order() -> Vec<PathBuf> {
        vec![
            PathBuf::from("/w/app"),
            PathBuf::from("/w/app-feature"),
            PathBuf::from("/w/notes"),
        ]
    }

    #[test]
    fn the_work_trees_keep_the_column_s_order() {
        let keys = [
            key("/w/app"),
            key("/w/notes"),
            key("/w/app-feature"),
            key("/w/app"),
        ];
        assert_eq!(
            order(&keys),
            [
                PathBuf::from("/w/app"),
                PathBuf::from("/w/notes"),
                PathBuf::from("/w/app-feature"),
            ],
            "a group where its first session stood"
        );
    }

    #[test]
    fn a_step_wraps_at_either_end() {
        let order = tree_order();
        let app = Path::new("/w/app");
        let last = Path::new("/w/notes");
        assert_eq!(step(&order, app, 1), Some(PathBuf::from("/w/app-feature")));
        assert_eq!(step(&order, last, 1), Some(PathBuf::from("/w/app")));
        assert_eq!(step(&order, app, -1), Some(PathBuf::from("/w/notes")));
        assert_eq!(step(&order, Path::new("/w/nowhere"), 1), None);
    }

    #[test]
    fn a_work_tree_comes_back_to_the_session_it_showed() {
        let group = Group {
            root: PathBuf::from("/w/app"),
            name: "app".into(),
            branch: Some("main".into()),
            sessions: vec![0, 2],
        };
        let pids = [10, 20, 30];
        assert_eq!(remembered(&group, Some(30), &pids), Some(2));
        assert_eq!(
            remembered(&group, Some(20), &pids),
            Some(0),
            "a session of another work tree is no last session here"
        );
        assert_eq!(remembered(&group, None, &pids), Some(0), "the first");
        let empty = Group {
            sessions: Vec::new(),
            ..group
        };
        assert_eq!(remembered(&empty, None, &pids), None);
    }
}
