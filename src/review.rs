//! The review panel: a snapshot at the start of every agent turn, and what changed since.

use std::{
    path::{Path, PathBuf},
    process::Command,
    rc::Rc,
    time::Instant,
};

use anyhow::{Context as _, bail};
use ely_gpui_component::git::Stretch;
use gpui::{AppContext, Context, SharedString, Task};

use crate::git::diff::hunks;

pub mod plan;
#[cfg(test)]
mod tests;
mod view;

/// The most checkpoints a folder keeps; past it the oldest goes.
const MAX: usize = 30;

/// A snapshot of the working tree at a turn's start: a git tree object, the real index untouched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checkpoint {
    /// The tree's hash, full.
    pub tree: String,
    /// When the turn started.
    pub at: Instant,
    /// What the session showed as its title, else what a turn is.
    pub title: String,
}

/// The review panel's state.
pub struct Review {
    /// Every folder's checkpoints, newest last.
    kept: Vec<(PathBuf, Checkpoint)>,
    /// The folder the shown session stands in.
    folder: Option<PathBuf>,
    /// The snapshot in flight.
    taking: Option<Task<()>>,
    /// The diff in flight.
    opening: Option<Task<()>>,
    /// The open diff, its lines or why there are none.
    diff: Option<Diff>,
    /// The restore awaiting its question, and the one under way.
    /// The checkpoint asked about: the folder it was asked in, its tree and what differs.
    plan: Option<(PathBuf, String, plan::Plan)>,
    restoring: Option<Task<()>>,
    /// What the last restore did, or why it did not.
    notice: Option<String>,
}

/// An open diff.
struct Diff {
    title: SharedString,
    lines: Result<Rc<Vec<Stretch>>, String>,
}

impl Default for Review {
    /// The panel starts empty; the folder comes with the shown session.
    fn default() -> Self {
        Self {
            kept: Vec::new(),
            folder: None,
            taking: None,
            opening: None,
            diff: None,
            plan: None,
            restoring: None,
            notice: None,
        }
    }
}

impl Review {
    /// Shows the checkpoints of the folder the session stands in.
    pub fn show(&mut self, folder: &Path, cx: &mut Context<Self>) {
        let folder = folder.to_path_buf();
        if self.folder.as_deref() == Some(folder.as_path()) {
            return;
        }
        self.folder = Some(folder);
        self.diff = None;
        cx.notify();
    }

    /// A turn started in `folder`: the working tree is snapshotted off the main thread.
    pub fn turn(&mut self, folder: PathBuf, title: String, cx: &mut Context<Self>) {
        if self.taking.is_some() || folder.as_os_str().is_empty() {
            return;
        }
        log::info!("review: a turn starts in {}", folder.display());
        let take = cx.background_spawn({
            let folder = folder.clone();
            async move { snapshot(&folder) }
        });
        self.taking = Some(cx.spawn(async move |review, cx| {
            let taken = take.await;
            review
                .update(cx, |review, cx| {
                    review.taking = None;
                    match taken {
                        Ok(tree) => push(
                            &mut review.kept,
                            &folder,
                            Checkpoint {
                                tree,
                                at: Instant::now(),
                                title,
                            },
                        ),
                        Err(error) => log::debug!("review: {}: {error:#}", folder.display()),
                    }
                    cx.notify();
                })
                .ok();
        }));
    }

    /// Opens what changed in the folder since `checkpoint`'s tree, as `git diff` reads it.
    pub fn open(&mut self, tree: String, cx: &mut Context<Self>) {
        let Some(folder) = self.folder.clone() else {
            return;
        };
        if self.opening.is_some() {
            return;
        }
        log::info!("review: the diff of {} opens", &tree[..7.min(tree.len())]);
        let short = format!("Since {}…", &tree[..7.min(tree.len())]);
        let read = cx.background_spawn(async move { since(&folder, &tree) });
        self.opening = Some(cx.spawn(async move |review, cx| {
            let read = read.await;
            review
                .update(cx, |review, cx| {
                    review.opening = None;
                    review.diff = Some(Diff {
                        title: short.into(),
                        lines: read.map(Rc::new).map_err(|error| format!("{error:#}")),
                    });
                    cx.notify();
                })
                .ok();
        }));
    }

    /// Closes the open diff.
    pub fn close(&mut self, cx: &mut Context<Self>) {
        if self.diff.take().is_some() {
            cx.notify();
        }
    }

    /// Reads what putting the working tree back to `tree` would change, and asks.
    pub fn ask_restore(&mut self, tree: String, cx: &mut Context<Self>) {
        let Some(asked) = self.folder.clone() else {
            return;
        };
        let folder = asked.clone();
        if self.restoring.is_some() || self.plan.is_some() {
            return;
        }
        log::info!(
            "review: a restore of {} is asked about",
            &tree[..7.min(tree.len())]
        );
        let read =
            cx.background_spawn({
                let folder = folder.clone();
                let tree = tree.clone();
                async move {
                    git(&folder, &["diff", "--name-status", &tree]).map(|out| plan::read(&out))
                }
            });
        self.restoring = Some(cx.spawn(async move |review, cx| {
            let read = read.await;
            review
                .update(cx, |review, cx| {
                    review.restoring = None;
                    match read {
                        Ok(plan) if plan.nothing_to_do() => {
                            review.notice =
                                Some("The folder already matches this checkpoint.".into());
                        }
                        Ok(plan) => review.plan = Some((asked, tree, plan)),
                        Err(error) => review.notice = Some(format!("{error:#}")),
                    }
                    cx.notify();
                })
                .ok();
        }));
    }

    /// Lets the question go without restoring.
    pub fn dismiss_restore(&mut self, cx: &mut Context<Self>) {
        if self.plan.take().is_some() {
            cx.notify();
        }
    }

    /// Puts the working tree back to the asked checkpoint, a snapshot of it taken first.
    pub fn confirm_restore(&mut self, cx: &mut Context<Self>) {
        let Some((folder, tree, plan)) = self.plan.take() else {
            return;
        };
        if self.restoring.is_some() {
            self.plan = Some((folder, tree, plan));
            return;
        }
        log::info!(
            "review: {} files go back to {}",
            plan.count(),
            &tree[..7.min(tree.len())]
        );
        let asked = plan::question(&plan);
        let restore = cx.background_spawn({
            let folder = folder.clone();
            let tree = tree.clone();
            let plan = plan.clone();
            async move { put_back(&folder, &tree, &plan) }
        });
        self.restoring = Some(cx.spawn(async move |review, cx| {
            let done = restore.await;
            review
                .update(cx, |review, cx| {
                    review.restoring = None;
                    match done {
                        Ok(safety) => {
                            push(
                                &mut review.kept,
                                &folder,
                                Checkpoint {
                                    tree: safety,
                                    at: Instant::now(),
                                    title: "Before restore".to_string(),
                                },
                            );
                            review.notice =
                                Some(format!("{asked} The folder before it is a checkpoint."));
                        }
                        Err(error) => review.notice = Some(format!("{error:#}")),
                    }
                    cx.notify();
                })
                .ok();
        }));
    }

    /// Lets the notice go.
    pub fn dismiss_notice(&mut self, cx: &mut Context<Self>) {
        if self.notice.take().is_some() {
            cx.notify();
        }
    }
}

/// Snapshots the folder, puts `tree` back in the working tree, and checks that only newer files remain.
fn put_back(top: &Path, tree: &str, plan: &plan::Plan) -> anyhow::Result<String> {
    let safety = snapshot(top).context("review: the snapshot before a restore failed")?;
    git(top, &["restore", "--source", tree, "--worktree", "--", "."])
        .context("review: the restore failed")?;
    let left = git(top, &["diff", "--name-only", tree])?;
    if !plan::converged(&left, plan) {
        bail!(
            "review: the restore did not converge; these still differ: {}",
            left.replace('\n', ", ")
        );
    }
    Ok(safety)
}

/// Adds a checkpoint, the folder's last one passed by when nothing changed; the oldest goes past MAX.
fn push(kept: &mut Vec<(PathBuf, Checkpoint)>, folder: &Path, checkpoint: Checkpoint) {
    if kept
        .iter()
        .rev()
        .find(|(kept_folder, _)| kept_folder == folder)
        .is_some_and(|(_, kept)| kept.tree == checkpoint.tree)
    {
        return;
    }
    kept.push((folder.to_path_buf(), checkpoint));
    let mine = kept
        .iter()
        .filter(|(kept_folder, _)| kept_folder == folder)
        .count();
    // This folder's oldest go, chosen by index: a range could take another folder's with them.
    for _ in 0..mine.saturating_sub(MAX) {
        if let Some(at) = kept.iter().position(|(kept, _)| kept == folder) {
            kept.remove(at);
        }
    }
}

/// The checkpoints of `folder`, newest first.
fn listed<'a>(kept: &'a [(PathBuf, Checkpoint)], folder: &Path) -> Vec<&'a Checkpoint> {
    kept.iter()
        .rev()
        .filter(|(kept_folder, _)| kept_folder == folder)
        .map(|(_, checkpoint)| checkpoint)
        .collect()
}

/// Snapshots `top`'s working tree through a copy of the index; the tree hash, or why not.
fn snapshot(top: &Path) -> anyhow::Result<String> {
    let gitdir = git(top, &["rev-parse", "--absolute-git-dir"])?;
    let gitdir = Path::new(gitdir.trim());
    let index = gitdir.join("terminai-review-index");
    // A repository before its first commit has no index: `add` writes one from nothing.
    if gitdir.join("index").exists() {
        std::fs::copy(gitdir.join("index"), &index).context("review: the index did not copy")?;
    }
    let taken = (|| {
        git_in(top, &["add", "-A"], [("GIT_INDEX_FILE", index.as_os_str())])?;
        git_in(
            top,
            &["write-tree"],
            [("GIT_INDEX_FILE", index.as_os_str())],
        )
    })();
    let _ = std::fs::remove_file(&index);
    taken
}

/// What changed between `tree` and the working tree, in Ely's stretches.
fn since(top: &Path, tree: &str) -> anyhow::Result<Vec<Stretch>> {
    let diff = git(
        top,
        &["diff", "--no-color", "--no-ext-diff", "--no-textconv", tree],
    )?;
    match hunks(&diff)? {
        Some(stretches) => Ok(stretches),
        None => bail!("review: the change is binary, so there is no text to show"),
    }
}

/// Runs git in `top`, its stdout as a string.
fn git(top: &Path, args: &[&str]) -> anyhow::Result<String> {
    git_in(top, args, [])
}

/// Runs git in `top` with `env` set, and fails loudly with its words.
fn git_in<const N: usize>(
    top: &Path,
    args: &[&str],
    env: [(&str, &std::ffi::OsStr); N],
) -> anyhow::Result<String> {
    let mut command = Command::new("git");
    command
        .arg("--no-pager")
        .args(["--no-optional-locks", "--literal-pathspecs"])
        .args(args)
        .current_dir(top);
    for (name, value) in env {
        command.env(name, value);
    }
    let output = command.output().context("review: git did not run")?;
    if !output.status.success() {
        bail!(
            "review: `git {}` failed in {}: {}",
            args.join(" "),
            top.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}
