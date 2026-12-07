//! Making a work tree from the sessions column.

use std::path::PathBuf;

use gpui::{Context, Window};

use super::Workspace;
use crate::{git::worktree::Added, settings::SettingsStore};

impl Workspace {
    /// Opens the work tree overlay over the shown session's repository.
    pub(super) fn open_worktree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.sessions.get(self.active) else {
            log::error!("worktree: no session names a repository");
            return;
        };
        let root = session.worktree().to_path_buf();
        if root.to_str().is_none() {
            log::error!(
                "worktree: {} is not a path text names, so no work tree opens",
                root.display()
            );
            return;
        }
        self.worktree
            .update(cx, |worktree, cx| worktree.show(root, window, cx));
    }

    /// Makes the work tree off the main thread, then shows what it did.
    pub(super) fn make_worktree(
        &mut self,
        root: PathBuf,
        branch: String,
        folder: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.worktree_task.is_some() {
            log::info!("worktree: one is still being made");
            return;
        }
        let adding = root.clone();
        let named = branch.clone();
        let where_ = folder.clone();
        let task = cx.spawn_in(window, async move |this, cx| {
            let added = cx
                .background_executor()
                .spawn(async move { crate::git::worktree::add(&adding, &named, &where_) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.worktree_done(added, root, branch, folder, window, cx)
            });
        });
        self.worktree_task = Some(task);
    }

    fn worktree_done(
        &mut self,
        added: anyhow::Result<Added>,
        root: PathBuf,
        branch: String,
        folder: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.worktree_task = None;
        let added = match added {
            Ok(added) => added,
            Err(error) => {
                log::error!("worktree: {error:#}");
                let problem = format!("{error:#}");
                let shown = folder.display().to_string();
                self.worktree.update(cx, |worktree, cx| {
                    worktree.show_problem(root, &branch, &shown, &problem, window, cx)
                });
                return;
            }
        };
        let where_ = match added {
            Added::Created(path) => {
                log::info!("worktree: {branch:?} made at {}", path.display());
                path
            }
            Added::Existing(path) => {
                log::info!("worktree: {branch:?} already stands at {}", path.display());
                path
            }
        };
        let command = where_
            .to_str()
            .and_then(|where_| SettingsStore::get(cx).command_for(where_))
            .map(str::to_string);
        if let Err(error) = self.open_session(where_.clone(), command, window, cx) {
            log::error!("worktree: no session in {}: {error:#}", where_.display());
        }
    }
}
