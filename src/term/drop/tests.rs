use super::*;

/// What `paths` type for `quote`.
fn typed_as(quote: Quote, all: &[&str]) -> String {
    let paths: Vec<PathBuf> = all.iter().map(PathBuf::from).collect();
    typed(&paths, quote).unwrap()
}

#[test]
fn a_posix_path_escapes_what_a_shell_reads_specially() {
    let typed = |all: &[&str]| typed_as(Quote::Posix, all);
    assert_eq!(typed(&["/tmp/a.txt"]), "/tmp/a.txt ");
    assert_eq!(typed(&["/tmp/my file.png"]), "/tmp/my\\ file.png ");
    assert_eq!(typed(&["/a/it's (1)&$x"]), "/a/it\\'s\\ \\(1\\)\\&\\$x ");
    assert_eq!(
        typed(&["/a/a^b~c#d"]),
        "/a/a\\^b\\~c\\#d ",
        "zsh's extendedglob"
    );
    assert_eq!(typed(&["/a/中文 b"]), "/a/中文\\ b ");
    assert_eq!(
        typed(&["/a", "/b c"]),
        "/a /b\\ c ",
        "each followed by a space"
    );
}

#[test]
fn a_powershell_path_is_single_quoted_with_its_quotes_doubled() {
    let typed = |all: &[&str]| typed_as(Quote::PowerShell, all);
    assert_eq!(typed(&["C:\\a.txt"]), "'C:\\a.txt' ");
    assert_eq!(typed(&["C:\\tmp\\it's.txt"]), "'C:\\tmp\\it''s.txt' ");
    assert_eq!(typed(&["C:\\$HOME $(1+1);x"]), "'C:\\$HOME $(1+1);x' ");
    assert_eq!(
        typed(&["C:\\a\u{2019}b"]),
        "'C:\\a\u{2019}\u{2019}b' ",
        "a curly quote"
    );
    assert_eq!(typed(&["/a b", "/c"]), "'/a b' '/c' ");
}

#[test]
fn a_path_with_a_control_character_types_nothing() {
    for quote in [Quote::Posix, Quote::PowerShell] {
        let paths = [PathBuf::from("/ok"), PathBuf::from("/tmp/a\nls")];
        let error = typed(&paths, quote).unwrap_err();
        assert!(error.to_string().contains("control character"), "{error}");
    }
}

#[test]
fn a_path_not_in_utf_8_is_refused_by_name() {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};

    let path = PathBuf::from(OsString::from_vec(b"/tmp/a\xffb".to_vec()));
    let error = typed(&[path], Quote::Posix).unwrap_err();
    let said = format!("{error:#}");
    assert!(said.contains("is no UTF-8 a session can type"), "{said}");
}

#[test]
fn real_shells_read_a_dropped_path_back_whole() {
    let paths = [
        "/tmp/my file.png",
        "/tmp/it's (1)&$x",
        "/tmp/a^b~c#d",
        "/tmp/中文 b",
        "/tmp/back\\slash",
        "/tmp/glob*?[x]",
        "/tmp/a{b,c}",
    ];
    let typed = typed_as(Quote::Posix, &paths);
    // The typed words go in unquoted, so the shell splits them as it would a prompt's line.
    let words = format!("set -- {typed}\nfor a in \"$@\"; do printf '%s\\n' \"$a\"; done");
    // zsh turns extendedglob on, where `^` is a pattern's own; the owner's shell runs it.
    let shells = [
        ("sh", String::new()),
        ("bash", String::new()),
        ("zsh", "setopt extendedglob\n".to_string()),
    ];
    for (shell, prelude) in shells {
        let script = format!("{prelude}{words}");
        let run = std::process::Command::new(shell)
            .args(["-c", &script])
            .output()
            .unwrap_or_else(|error| panic!("{shell}: {error}"));
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert!(run.status.success(), "{shell}: {stderr}");
        let read: Vec<&str> = std::str::from_utf8(&run.stdout)
            .expect("utf-8")
            .lines()
            .collect();
        assert_eq!(read, paths, "{shell} read the words back changed");
    }
}
