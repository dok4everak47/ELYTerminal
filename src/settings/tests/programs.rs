//! The programs a setting names, and how a session starts one.

use std::ffi::OsStr;

use super::paths::{find, runnable};
use crate::settings::*;

#[test]
fn a_shell_names_a_program_or_none() {
    let shell = |shell: &str| Settings {
        shell: shell.into(),
        ..Settings::default()
    };
    assert!(shell("").validate().is_ok(), "the login shell");
    assert!(shell("sh").validate().is_ok(), "a name on PATH");
    let error = shell("/no/such/shell").validate().expect_err("no file");
    let said = "shell is \"/no/such/shell\", which names no program";
    assert_eq!(error.to_string(), said);
    assert!(shell("bin/sh").validate().is_err(), "a relative path");
    {
        let sh = find("shell", "sh", OsStr::new("/bin")).expect("sh");
        assert_eq!(sh, "/bin/sh");
        let root = OsStr::new("/");
        assert!(
            find("shell", "bin/sh", root).is_err(),
            "a relative path, though / holds bin/sh"
        );
        assert!(shell("/bin/sh").validate().is_ok());
        assert!(shell("/bin").validate().is_err(), "a folder");
        assert!(
            shell("/etc/hosts").validate().is_err(),
            "a file that does not run"
        );
    }
}

#[test]
fn an_editor_names_a_program_or_none() {
    let editor = |editor: &str| Settings {
        editor: editor.into(),
        ..Settings::default()
    };
    assert!(editor("").validate().is_ok(), "no editor");
    assert!(editor("/bin/sh").validate().is_ok());
    let error = editor("/no/such/editor").validate().expect_err("no file");
    assert_eq!(
        error.to_string(),
        "editor is \"/no/such/editor\", which names no program"
    );
}

#[test]
fn a_shell_runs_for_this_user_from_a_full_folder() {
    use std::{fs, os::unix::fs::PermissionsExt};
    let folder = std::env::temp_dir().join(format!("terminai-shell-{}", std::process::id()));
    fs::create_dir_all(&folder).expect("a test folder");
    let file = folder.join("review-shell");
    fs::write(&file, "#!/bin/sh\n").expect("a script");
    // Root may run what any execute bit allows.
    let root = unsafe { libc::geteuid() } == 0;
    for (mode, runs) in [(0o644, false), (0o641, root), (0o755, true)] {
        fs::set_permissions(&file, fs::Permissions::from_mode(mode)).expect("a mode");
        assert_eq!(runnable(&file), runs, "mode {mode:o}");
    }
    let found = find("shell", "review-shell", folder.as_os_str()).expect("a program");
    assert_eq!(Path::new(&found), file);
}

#[cfg(target_os = "linux")]
#[test]
fn a_program_at_a_path_not_in_utf_8_counts_for_none() {
    use std::{
        ffi::OsString,
        fs,
        os::unix::{ffi::OsStringExt, fs::PermissionsExt},
        path::PathBuf,
    };
    let folder = env::temp_dir().join(format!("terminai-bytes-{}-", std::process::id()));
    let mut name = folder.into_os_string().into_vec();
    name.push(0xff);
    let folder = PathBuf::from(OsString::from_vec(name));
    fs::create_dir_all(&folder).expect("a folder named in raw bytes");
    let file = folder.join("review-shell");
    fs::write(&file, "#!/bin/sh\n").expect("a script");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).expect("755");
    assert!(runnable(&file), "the file runs");
    let error = find("shell", "review-shell", folder.as_os_str()).expect_err("not UTF-8");
    assert!(error.to_string().ends_with("which is not UTF-8"), "{error}");
    fs::remove_dir_all(&folder).expect("cleanup");
}

#[test]
fn a_relative_folder_counts_for_none() {
    // Tests run in the crate, whose scripts folder holds a program.
    let scripts = OsStr::new("scripts");
    assert!(runnable(Path::new("scripts/check.sh")));
    assert!(find("shell", "check.sh", scripts).is_err());
}
