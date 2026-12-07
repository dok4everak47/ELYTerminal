//! The launcher's reading of a folder, apart from its overlay.

use std::{env, fs, path::PathBuf};

use super::one_line;
use crate::paths::read as folder;

/// A fresh folder under the temp dir, resolved as the launcher resolves one.
fn home(name: &str) -> PathBuf {
    let path = env::temp_dir().join(format!("terminai-launcher-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).expect("a home folder");
    path.canonicalize().expect("a home folder")
}

#[test]
fn a_folder_reads_as_a_shell_reads_it() {
    let home = home("read");
    let project = home.join("project");
    fs::create_dir(&project).expect("a folder");
    assert_eq!(folder("~", &home).expect("home"), home);
    assert_eq!(folder("~/project", &home).expect("a folder"), project);
    assert_eq!(
        folder("project", &home).expect("a relative folder"),
        project
    );
    assert_eq!(
        folder(&project.display().to_string(), &home).expect("a full path"),
        project
    );
}

#[test]
fn a_file_is_no_folder_and_says_so() {
    let home = home("file");
    fs::write(home.join("notes.txt"), "x").expect("a file");
    let error = folder("notes.txt", &home).expect_err("a file is no folder");
    assert!(error.to_string().contains("is no folder"), "{error}");
    let error = folder("", &home).expect_err("an empty field");
    assert_eq!(error.to_string(), "the folder is empty");
    let error = folder("~someone", &home).expect_err("another user's home");
    assert!(
        error.to_string().contains("use ~ or a full path"),
        "{error}"
    );
}

#[test]
fn a_command_reads_as_one_line() {
    assert!(one_line("claude --continue").is_ok());
    assert!(one_line("").is_ok(), "no command runs the shell alone");
    let error = one_line("claude\ncodex").expect_err("two lines");
    assert_eq!(error.to_string(), "the command runs more than one line");
}
