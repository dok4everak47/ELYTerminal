use std::{
    ffi::OsString,
    os::unix::ffi::OsStringExt,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, bail};

use super::{git, said};

/// A session's folder in git: the work tree it lies in and the branch it is on, and the lines its changes add and drop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    /// The work tree's root, which every session in it shares.
    pub root: PathBuf,
    pub branch: String,
    pub added: u32,
    pub removed: u32,
    /// The commits the branch is ahead of, and behind, its upstream; both none without one.
    pub ahead: u32,
    pub behind: u32,
}

/// Reads `folder`'s work tree, the branch and the lines it changed against HEAD; none outside a work tree.
pub fn summary(folder: &Path) -> anyhow::Result<Option<Summary>> {
    let inside = git(folder, &["rev-parse", "--is-inside-work-tree"], &[])?;
    if !inside.status.success() {
        let error = said(&inside);
        if error.contains("not a git repository") {
            return Ok(None);
        }
        bail!("git: rev-parse in {} failed: {error}", folder.display());
    }
    if inside.stdout.trim_ascii() != b"true" {
        return Ok(None);
    }
    let root = work_tree(folder)?;
    let branch = named(folder)?;
    let (added, removed) = changed_lines(folder)?;
    let (ahead, behind) = ahead_behind(folder)?;
    Ok(Some(Summary {
        root,
        branch,
        added,
        removed,
        ahead,
        behind,
    }))
}

/// The root of the work tree `folder` lies in.
fn work_tree(folder: &Path) -> anyhow::Result<PathBuf> {
    let output = git(folder, &["rev-parse", "--show-toplevel"], &[])?;
    if !output.status.success() {
        bail!(
            "git: rev-parse --show-toplevel in {} failed: {}",
            folder.display(),
            said(&output)
        );
    }
    let path = output.stdout.strip_suffix(b"\n").unwrap_or(&output.stdout);
    Ok(PathBuf::from(OsString::from_vec(path.to_vec())))
}

/// The branch `folder` is on; its commit while HEAD is detached, `HEAD` before the first.
fn named(folder: &Path) -> anyhow::Result<String> {
    let branch = ["symbolic-ref", "--short", "-q", "HEAD"];
    let branch = git(folder, &branch, &[])?;
    if branch.status.success() {
        return Ok(String::from_utf8_lossy(&branch.stdout).trim().to_string());
    }
    let commit = git(folder, &["rev-parse", "HEAD"], &[])?;
    if !commit.status.success() {
        return Ok("HEAD".into());
    }
    Ok(String::from_utf8_lossy(&commit.stdout)
        .trim()
        .chars()
        .take(7)
        .collect())
}

/// The commits `folder`'s branch is ahead of and behind its upstream; both none without one.
fn ahead_behind(folder: &Path) -> anyhow::Result<(u32, u32)> {
    let output = git(
        folder,
        &["rev-list", "--count", "--left-right", "HEAD...@{upstream}"],
        &[],
    )?;
    if !output.status.success() {
        // A branch with no upstream is the common case: nothing to compare against.
        if said(&output).contains("no upstream") || said(&output).contains("unknown revision") {
            return Ok((0, 0));
        }
        log::warn!(
            "git: rev-list for ahead/behind in {} failed: {}",
            folder.display(),
            said(&output)
        );
        return Ok((0, 0));
    }
    // `--count --left-right` prints the two counts on one line, tab-separated: ahead, behind.
    let line = output
        .stdout
        .split(|&byte| byte == b'\n')
        .find(|line| !line.is_empty());
    let (left, right) = line
        .map(|line| {
            let mut fields = line.splitn(2, |&byte| byte == b'\t');
            (fields.next(), fields.next())
        })
        .unwrap_or((None, None));
    let ahead = left
        .map(|bytes| String::from_utf8_lossy(bytes).trim().parse().unwrap_or(0))
        .unwrap_or(0);
    let behind = right
        .map(|bytes| String::from_utf8_lossy(bytes).trim().parse().unwrap_or(0))
        .unwrap_or(0);
    Ok((ahead, behind))
}

/// The lines `folder`'s changes add and drop against HEAD; none before the first commit.
fn changed_lines(folder: &Path) -> anyhow::Result<(u32, u32)> {
    let output = git(folder, &["diff", "--numstat", "HEAD"], &[])?;
    if !output.status.success() {
        let error = said(&output);
        // HEAD is absent before the first commit, and nothing has changed against nothing.
        if error.contains("ambiguous argument 'HEAD'") {
            return Ok((0, 0));
        }
        bail!("git: diff in {} failed: {error}", folder.display());
    }
    let (mut added, mut removed) = (0, 0);
    for line in output.stdout.split(|&byte| byte == b'\n') {
        let mut fields = line.splitn(3, |&byte| byte == b'\t');
        let (Some(add), Some(drop)) = (fields.next(), fields.next()) else {
            continue;
        };
        added += count(add)?;
        removed += count(drop)?;
    }
    Ok((added, removed))
}

/// A `--numstat` count; a `-` for a binary file counts as none.
fn count(field: &[u8]) -> anyhow::Result<u32> {
    if field == b"-" {
        return Ok(0);
    }
    let shown = String::from_utf8_lossy(field);
    shown
        .parse()
        .with_context(|| format!("git: numstat count {shown:?} is no number"))
}
