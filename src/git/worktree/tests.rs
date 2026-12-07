//! Adding work trees, in a repository of the test's own.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use super::*;

/// A fresh folder under the temp dir.
fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("terminai-{name}-{}", std::process::id()));
    if folder.exists() {
        fs::remove_dir_all(&folder).expect("a stale test folder goes");
    }
    fs::create_dir_all(&folder).expect("a test folder");
    folder
}

/// Runs git in `root`, asserting it worked.
fn prepare(root: &Path, args: &[&str]) {
    let done = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .expect("git runs");
    let error = String::from_utf8_lossy(&done.stderr);
    assert!(done.status.success(), "git {args:?}: {error}");
}

/// A fresh folder beside `root`, named from it.
fn sibling(root: &Path, name: &str) -> PathBuf {
    let root = root.file_name().expect("a name").to_string_lossy();
    let path = root_path(root.as_ref(), name);
    let _ = fs::remove_dir_all(&path);
    path
}

fn root_path(root: &str, name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("{root}-{name}"))
}

/// A repository on `main` with one commit.
fn repository(name: &str) -> PathBuf {
    let root = folder(name);
    prepare(&root, &["init", "-q", "-b", "main"]);
    for [key, value] in [
        ["user.name", "Ely"],
        ["user.email", "ely@example.com"],
        ["commit.gpgsign", "false"],
        ["core.hooksPath", "no-hooks"],
    ] {
        prepare(&root, &["config", key, value]);
    }
    fs::write(root.join("readme"), "one").expect("a file");
    prepare(&root, &["add", "readme"]);
    prepare(&root, &["commit", "-q", "-m", "one"]);
    root
}

#[test]
fn a_new_branch_gets_a_work_tree_that_is_its_own() {
    let root = repository("worktree-new");
    let where_ = sibling(&root, "branch");
    let added = add(&root, "feature", &where_).expect("a work tree");
    assert!(matches!(added, Added::Created(_)));
    assert!(where_.join("readme").is_file());
    let head = Command::new("git")
        .arg("-C")
        .arg(&where_)
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .output()
        .expect("git runs");
    assert_eq!(String::from_utf8_lossy(&head.stdout).trim(), "feature");
}

#[test]
fn a_branch_that_has_a_work_tree_gives_its_folder_back() {
    let root = repository("worktree-existing");
    let first = sibling(&root, "one");
    add(&root, "feature", &first).expect("a work tree");
    let second = sibling(&root, "two");
    match add(&root, "feature", &second).expect("the one it has") {
        Added::Existing(path) => {
            assert_eq!(path, first.canonicalize().expect("the first work tree"))
        }
        Added::Created(_) => panic!("a second work tree for one branch"),
    }
}

#[test]
fn a_folder_holding_files_is_refused() {
    let root = repository("worktree-full");
    let where_ = sibling(&root, "branch");
    fs::create_dir_all(&where_).expect("a folder");
    fs::write(where_.join("kept"), "mine").expect("a file");
    let error = add(&root, "feature", &where_).expect_err("a full folder");
    assert!(error.to_string().contains("is not empty"), "{error}");
    let listed = Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["branch", "--list", "feature"])
        .output()
        .expect("git runs");
    assert!(String::from_utf8_lossy(&listed.stdout).trim().is_empty());
}

#[test]
fn an_empty_folder_is_taken_away_and_made_again() {
    let root = repository("worktree-empty");
    let where_ = sibling(&root, "branch");
    fs::create_dir_all(&where_).expect("an empty folder");
    let added = add(&root, "feature", &where_).expect("a work tree");
    assert!(matches!(added, Added::Created(_)));
}
