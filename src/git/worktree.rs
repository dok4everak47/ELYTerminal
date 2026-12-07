//! Adding a work tree, and finding the one a branch already has.

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, bail};

use super::{git, said};

#[cfg(test)]
mod tests;

/// What adding a work tree did.
#[derive(Debug)]
pub enum Added {
    /// The work tree was made, at this path.
    Created(PathBuf),
    /// The branch already had a work tree, at this path.
    Existing(PathBuf),
}

/// A work tree for `branch` at `folder`, made or already there.
pub fn add(root: &Path, branch: &str, folder: &Path) -> anyhow::Result<Added> {
    let branch = branch.trim();
    anyhow::ensure!(!branch.is_empty(), "the branch is empty");
    if let Some(existing) = worktree_of(root, branch)? {
        log::info!("worktree: {branch:?} already has {}", existing.display());
        return Ok(Added::Existing(existing));
    }
    prepare(folder)?;
    let known = branch_exists(root, branch)?;
    let mut args: Vec<OsString> = vec!["worktree".into(), "add".into()];
    if !known {
        args.extend(["-b".into(), branch.into()]);
    }
    args.push(folder.as_os_str().to_os_string());
    if known {
        args.push(branch.into());
    }
    let output = git(root, &args, &[])
        .with_context(|| format!("git: worktree add in {} did not run", root.display()))?;
    if !output.status.success() {
        bail!("git: worktree add for {branch:?} failed: {}", said(&output));
    }
    let made = folder
        .canonicalize()
        .unwrap_or_else(|_| folder.to_path_buf());
    log::info!("worktree: {branch:?} added at {}", made.display());
    Ok(Added::Created(made))
}

/// The folder the branch already has a work tree in, if it has one.
fn worktree_of(root: &Path, branch: &str) -> anyhow::Result<Option<PathBuf>> {
    let output = git(root, &["worktree", "list", "--porcelain"], &[])?;
    if !output.status.success() {
        bail!(
            "git: worktree list in {} failed: {}",
            root.display(),
            said(&output)
        );
    }
    let mut path: Option<PathBuf> = None;
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        if let Some(where_) = line.strip_prefix("worktree ") {
            path = Some(PathBuf::from(where_));
        } else if let Some(refs) = line.strip_prefix("branch refs/heads/") {
            if refs == branch {
                return Ok(path.map(|path| path.canonicalize().unwrap_or(path)));
            }
        } else if line.is_empty() {
            path = None;
        }
    }
    Ok(None)
}

/// Whether the repository already has a local branch called `branch`.
fn branch_exists(root: &Path, branch: &str) -> anyhow::Result<bool> {
    let refs = format!("refs/heads/{branch}");
    let output = git(root, &["show-ref", "--verify", "--quiet", &refs], &[])?;
    Ok(output.status.success())
}

/// Refuses a folder that holds files, and takes an empty one away so git may make it.
fn prepare(folder: &Path) -> anyhow::Result<()> {
    if !folder.exists() {
        return Ok(());
    }
    anyhow::ensure!(folder.is_dir(), "{} is no folder", folder.display());
    let mut entries =
        fs::read_dir(folder).with_context(|| format!("{} cannot be read", folder.display()))?;
    if entries.next().is_some() {
        bail!("{} is not empty", folder.display());
    }
    drop(entries);
    fs::remove_dir(folder).with_context(|| format!("{} cannot be removed", folder.display()))?;
    log::info!("worktree: removed the empty folder {}", folder.display());
    Ok(())
}
