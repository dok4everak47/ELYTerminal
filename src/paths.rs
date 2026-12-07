//! A folder as a shell reads it.

use std::path::{Path, PathBuf};

use anyhow::Context as _;

/// `input` made whole: `~`, `~/x` and a relative path from `home`.
pub fn expand(input: &str, home: &Path) -> anyhow::Result<PathBuf> {
    let input = input.trim();
    anyhow::ensure!(!input.is_empty(), "the folder is empty");
    anyhow::ensure!(
        !input.starts_with('~') || input == "~" || input.starts_with("~/"),
        "{input:?} is no folder this app reads; use ~ or a full path"
    );
    let path = if input == "~" {
        home.to_path_buf()
    } else if let Some(rest) = input.strip_prefix("~/") {
        home.join(rest)
    } else {
        PathBuf::from(input)
    };
    Ok(if path.is_absolute() {
        path
    } else {
        home.join(path)
    })
}

/// The folder `input` names: a real folder, its symlinks resolved, which text names.
pub fn read(input: &str, home: &Path) -> anyhow::Result<PathBuf> {
    let path = expand(input, home)?;
    let path = path
        .canonicalize()
        .with_context(|| format!("{} is no folder", path.display()))?;
    anyhow::ensure!(path.is_dir(), "{} is no folder", path.display());
    anyhow::ensure!(
        path.to_str().is_some(),
        "{} is not a path text names",
        path.display()
    );
    Ok(path)
}

/// The path `input` names, which need not exist yet; its folder must.
pub fn target(input: &str, home: &Path) -> anyhow::Result<PathBuf> {
    let path = expand(input, home)?;
    let parent = path.parent().context("the path has no folder")?;
    let name = path.file_name().context("the path names no folder")?;
    let parent = parent
        .canonicalize()
        .with_context(|| format!("{} is no folder", parent.display()))?;
    Ok(parent.join(name))
}
