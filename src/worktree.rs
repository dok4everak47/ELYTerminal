//! The overlay that makes a work tree.

use std::path::{Path, PathBuf};

use ely_gpui_component::forms::{InputEvent, TextInput};
use gpui::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyBinding,
    SharedString, Subscription, Window, actions,
};

#[cfg(test)]
mod tests;
pub mod view;

/// The overlay's key context, its inputs' under it.
pub const CONTEXT: &str = "Worktree";
pub const INPUT: &str = "Worktree > ElyInput";

actions!(terminai, [NewWorktree, WorktreeConfirm, WorktreeCancel]);

/// What the overlay asks for once its fields pass.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorktreeEvent {
    /// A work tree for `branch` at `folder`, in the repository `root`.
    Create {
        root: PathBuf,
        branch: String,
        folder: PathBuf,
    },
}

/// The overlay's state: the repository, its two fields, and the reason it stays open.
pub struct Worktree {
    root: PathBuf,
    branch: Entity<TextInput>,
    folder: Entity<TextInput>,
    /// The folder the branch last set, so a hand-typed folder stays.
    auto: String,
    /// True while git makes the work tree, so the fields stay and a second Enter waits.
    busy: bool,
    error: Option<SharedString>,
    open: bool,
    restore: Option<FocusHandle>,
    _branch: Subscription,
    _folder: Subscription,
}

impl EventEmitter<WorktreeEvent> for Worktree {}

/// Binds the overlay's keys after Ely's, so its deeper context wins over the inputs' own.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("enter", WorktreeConfirm, Some(INPUT)),
        KeyBinding::new("escape", WorktreeCancel, Some(INPUT)),
        KeyBinding::new("escape", WorktreeCancel, Some(CONTEXT)),
    ]);
}

impl Worktree {
    /// The overlay starts closed, its fields empty.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let branch = cx.new(|cx| TextInput::new(window, cx).placeholder("feature/name"));
        let folder = cx.new(|cx| {
            TextInput::new(window, cx).placeholder("Empty takes the folder beside the repository")
        });
        let _branch = cx.subscribe(&branch, |this, input, event: &InputEvent, cx| {
            if let InputEvent::Changed = event {
                this.branch_changed(input.read(cx).text().to_string(), cx);
            }
        });
        let _folder = cx.subscribe(&folder, |this, _, event: &InputEvent, cx| {
            if let InputEvent::Changed = event {
                this.error = None;
                cx.notify();
            }
        });
        Self {
            root: PathBuf::new(),
            branch,
            folder,
            auto: String::new(),
            busy: false,
            error: None,
            open: false,
            restore: None,
            _branch,
            _folder,
        }
    }

    /// Opens the overlay over the repository `root`.
    pub fn show(&mut self, root: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.open_with(root, "", "", None, window, cx);
    }

    /// Opens it again with the reason git did not make the work tree.
    pub fn show_problem(
        &mut self,
        root: PathBuf,
        branch: &str,
        folder: &str,
        problem: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_with(root, branch, folder, Some(problem.into()), window, cx);
    }

    fn open_with(
        &mut self,
        root: PathBuf,
        branch: &str,
        folder: &str,
        error: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.restore = window.focused(&*cx);
        self.root = root;
        self.open = true;
        self.busy = false;
        self.auto = default_folder(&self.root, branch.trim());
        self.branch
            .update(cx, |input, cx| input.set_text(branch, cx));
        self.folder
            .update(cx, |input, cx| input.set_text(folder, cx));
        // The fields' own changes clear the error, so it goes in last.
        self.error = error;
        window.focus(&self.branch.focus_handle(cx), cx);
        log::info!("worktree: opened over {}", self.root.display());
        cx.notify();
    }

    /// Closes the overlay and gives the focus back.
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            log::info!("worktree: a work tree is still being made");
            return;
        }
        self.open = false;
        if let Some(restore) = self.restore.take() {
            window.focus(&restore, cx);
        }
        log::info!("worktree: closed");
        cx.notify();
    }

    /// Closes once git finished, or stays for the reason it failed.
    pub fn finish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.busy = false;
        self.close(window, cx);
    }

    fn branch_changed(&mut self, branch: String, cx: &mut Context<Self>) {
        let folder = self.folder.read(cx).text().to_string();
        if folder.is_empty() || folder == self.auto {
            let next = default_folder(&self.root, branch.trim());
            self.auto = next.clone();
            self.folder.update(cx, |input, cx| input.set_text(next, cx));
        }
        self.error = None;
        cx.notify();
    }

    /// Reads the fields; a branch or folder that cannot be used keeps the overlay.
    fn confirm(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            log::info!("worktree: a work tree is already being made");
            return;
        }
        let branch = self.branch.read(cx).text().trim().to_string();
        let Some(home) = dirs::home_dir() else {
            self.error = Some("This machine names no home folder.".into());
            cx.notify();
            return;
        };
        let folder = self.folder.read(cx).text().trim().to_string();
        let folder = if folder.is_empty() {
            default_folder(&self.root, &branch)
        } else {
            folder
        };
        let said = match (branch.is_empty(), folder.is_empty()) {
            (true, _) => "The branch is empty.".to_string(),
            (_, true) => format!("{} has no folder beside it.", self.root.display()),
            _ => String::new(),
        };
        if !said.is_empty() {
            self.error = Some(said.into());
            cx.notify();
            return;
        }
        let folder = match crate::paths::target(&folder, &home) {
            Ok(folder) => folder,
            Err(error) => {
                self.error = Some(format!("{error:#}").into());
                cx.notify();
                return;
            }
        };
        self.busy = true;
        self.error = None;
        cx.notify();
        log::info!(
            "worktree: {branch:?} at {} in {}",
            folder.display(),
            self.root.display()
        );
        cx.emit(WorktreeEvent::Create {
            root: self.root.clone(),
            branch,
            folder,
        });
    }
}

/// The folder a branch takes beside the repository: its name, then the branch with its slashes dashed.
pub(super) fn default_folder(root: &Path, branch: &str) -> String {
    if branch.is_empty() {
        return String::new();
    }
    let name = root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let branch = branch.replace(['/', '\\'], "-");
    root.parent()
        .map(|parent| {
            parent
                .join(format!("{name}-{branch}"))
                .display()
                .to_string()
        })
        .unwrap_or_default()
}
