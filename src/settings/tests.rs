//! The settings' checks, apart from the model they check.

use super::*;
use crate::sessions::Accent;

#[test]
fn defaults_are_valid() {
    Settings::default().validate().expect("defaults pass");
}

#[test]
fn a_value_out_of_range_names_its_field() {
    let settings = Settings {
        line_height: 2.5,
        ..Settings::default()
    };
    let error = settings.validate().expect_err("2.5 is too tall");
    assert_eq!(error.to_string(), "line_height is 2.5, outside 1 to 2");
    let settings = Settings {
        scrollback: 100_001,
        ..Settings::default()
    };
    let error = settings.validate().expect_err("too many lines");
    assert_eq!(
        error.to_string(),
        "scrollback is 100001, outside 0 to 100000"
    );
    let settings = Settings {
        window_width: 50.0,
        ..Settings::default()
    };
    let error = settings.validate().expect_err("too narrow");
    assert_eq!(
        error.to_string(),
        "window_width is 50, outside 100 to 16384"
    );
    let settings = Settings {
        panel_width: 1000.0,
        ..Settings::default()
    };
    let error = settings.validate().expect_err("too wide");
    assert_eq!(error.to_string(), "panel_width is 1000, outside 160 to 960");
}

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

#[test]
fn a_nan_is_out_of_range() {
    let settings = Settings {
        font_size: f32::NAN,
        ..Settings::default()
    };
    assert!(settings.validate().is_err());
}

#[test]
fn a_background_image_names_a_readable_file_or_none() {
    use std::fs::{self, Permissions};
    use std::os::unix::fs::PermissionsExt;

    let image = |image: &str| Settings {
        background_image: image.into(),
        ..Settings::default()
    };
    assert!(image("").validate().is_ok(), "no image");
    let error = image("wall.png").validate().expect_err("a relative path");
    assert_eq!(
        error.to_string(),
        "background_image is \"wall.png\", which is not a full path"
    );
    let error = image("/no/such/wall.png").validate().expect_err("no file");
    assert_eq!(
        error.to_string(),
        "background_image is \"/no/such/wall.png\", which names no file"
    );
    let folder = env::temp_dir().join(format!("terminai-image-{}", std::process::id()));
    fs::create_dir_all(&folder).expect("a test folder");
    let file = folder.join("wall.png");
    fs::write(&file, b"png").expect("a test image");
    let at = file.to_str().expect("a UTF-8 temp path");
    assert!(image(at).validate().is_ok(), "a file at a full path");
    assert!(
        image(folder.to_str().expect("a UTF-8 temp path"))
            .validate()
            .is_err(),
        "a folder"
    );
    // Root may read what any mode allows.
    if unsafe { libc::geteuid() } != 0 {
        fs::set_permissions(&file, Permissions::from_mode(0o000)).expect("a mode");
        let error = image(at).validate().expect_err("unreadable");
        assert!(
            error.to_string().contains("which cannot be read"),
            "{error}"
        );
    }
    fs::remove_dir_all(&folder).expect("cleanup");
}

#[test]
fn restoring_the_background_image_takes_all_three_fields_back() {
    use std::fs;

    let folder = env::temp_dir().join(format!("terminai-restore-{}", std::process::id()));
    fs::create_dir_all(&folder).expect("a test folder");
    let file = folder.join("wall.png");
    fs::write(&file, b"png").expect("a test image");
    let named = file.to_str().expect("a UTF-8 temp path");
    let fresh = Settings::default();
    let moved = Settings {
        background_image: named.into(),
        background_image_opacity: 0.4,
        background_image_veil: 0.9,
        ..Settings::default()
    };
    assert!(fresh.background_is_default(), "a new settings stands there");
    assert!(!moved.background_is_default(), "a picture has been set");
    let mut restored = moved;
    restored.restore_background();
    assert!(restored.background_is_default(), "restore lands");
    assert_eq!(restored.background_image, IMAGE_DEFAULTS.image);
    assert_eq!(restored.background_image_opacity, IMAGE_DEFAULTS.opacity);
    assert_eq!(restored.background_image_veil, IMAGE_DEFAULTS.veil);
    // A new settings is what restore yields, so the two cannot drift apart.
    let from_default = (
        Settings::default().background_image_opacity,
        Settings::default().background_image_veil,
    );
    assert_eq!(
        (
            restored.background_image_opacity,
            restored.background_image_veil
        ),
        from_default,
        "the same numbers a new settings uses"
    );
    // Restoring again changes nothing.
    let mut again = restored.clone();
    again.restore_background();
    assert_eq!(again, restored, "restore twice is restore once");
    restored.validate().expect("the restore validates");
    fs::remove_dir_all(&folder).expect("cleanup");
}

#[test]
fn an_image_opacity_outside_its_range_names_its_field() {
    let settings = Settings {
        background_image_opacity: 2.0,
        ..Settings::default()
    };
    let error = settings.validate().expect_err("too strong");
    assert_eq!(
        error.to_string(),
        "background_image_opacity is 2, outside 0 to 1"
    );
}

#[test]
fn a_veil_outside_its_range_names_its_field() {
    let settings = Settings {
        background_image_veil: -0.1,
        ..Settings::default()
    };
    let error = settings.validate().expect_err("too clear");
    assert_eq!(
        error.to_string(),
        "background_image_veil is -0.1, outside 0 to 1"
    );
}

#[test]
fn fallback_fonts_are_none_unless_named_and_none_is_empty() {
    let older: Settings = serde_json::from_str(r#"{"font_family":"Menlo"}"#).expect("parses");
    assert!(older.font_fallbacks.is_empty(), "a file from before");
    let named: Settings =
        serde_json::from_str(r#"{"font_fallbacks":["Kaiti SC","Noto Sans CJK SC"]}"#)
            .expect("parses");
    assert_eq!(named.font_fallbacks, ["Kaiti SC", "Noto Sans CJK SC"]);
    named.validate().expect("named families pass");
    let empty = Settings {
        font_fallbacks: vec!["Kaiti SC".into(), String::new()],
        ..Settings::default()
    };
    let error = empty.validate().expect_err("an empty family");
    assert_eq!(error.to_string(), "font_fallbacks holds an empty family");
}

#[test]
fn start_in_closed_parses() {
    let settings: Settings = serde_json::from_str(r#"{"start_in":"closed"}"#).expect("parses");
    assert_eq!(settings.start_in, StartIn::Closed);
}

#[test]
fn the_kept_folder_starts_while_it_is_still_a_folder() {
    let mut settings: Settings =
        serde_json::from_str(r#"{"start_in":"last","last_folder":"/"}"#).expect("parses");
    let home = PathBuf::from("/Users/ely");
    assert_eq!(settings.kept_folder(&home), Path::new("/"));
    settings.last_folder = "/terminai-no-such-folder".into();
    assert_eq!(
        settings.kept_folder(&home),
        home,
        "a kept folder that is gone"
    );
    settings.start_in = StartIn::Home;
    settings.last_folder = "/".into();
    assert_eq!(settings.kept_folder(&home), home, "Start in asks for home");
}

#[test]
fn a_file_without_a_folder_keeps_none() {
    let settings: Settings = serde_json::from_str(r#"{"start_in":"last"}"#).expect("parses");
    assert_eq!(settings.start_in, StartIn::Last);
    assert!(settings.last_folder.is_empty(), "no folder kept yet");
    assert_eq!(
        settings.kept_folder(Path::new("/Users/ely")),
        Path::new("/Users/ely")
    );
}

#[test]
fn the_pet_parses_and_a_file_without_it_keeps_ely() {
    let settings: Settings = serde_json::from_str(r#"{"pet":"nai"}"#).expect("parses");
    assert_eq!(settings.pet, Pet::Nai);
    let settings: Settings = serde_json::from_str(r#"{"ely":true}"#).expect("parses");
    assert_eq!(settings.pet, Pet::Ely, "a file that names no pet");
}

#[test]
fn an_unknown_theme_fails() {
    let settings = Settings {
        dark_theme: Some(String::new()),
        ..Settings::default()
    };
    assert_eq!(
        settings.validate().expect_err("empty").to_string(),
        "dark_theme is \"\", no built-in theme"
    );
    let settings = Settings {
        theme: "mocha".into(),
        ..Settings::default()
    };
    assert_eq!(
        settings.validate().expect_err("unknown").to_string(),
        "theme is \"mocha\", no built-in theme"
    );
}

#[test]
fn a_selection_copies_where_the_choice_says() {
    let parsed = |written: &str| {
        serde_json::from_str::<Settings>(written).map(|settings| settings.copy_on_select)
    };
    assert_eq!(
        parsed(r#"{"copy_on_select":true}"#).expect("a file from before"),
        CopyOnSelect::Both,
        "a file from before that said yes copies both ways"
    );
    assert_eq!(
        parsed(r#"{"copy_on_select":false}"#).expect("a file from before"),
        CopyOnSelect::None
    );
    assert_eq!(
        parsed(r#"{"copy_on_select":"clipboard"}"#).expect("a choice"),
        CopyOnSelect::Clipboard
    );
    assert!(
        parsed(r#"{"copy_on_select":"everywhere"}"#).is_err(),
        "a choice no one offers is refused"
    );
    assert_eq!(
        Settings::default().copy_on_select,
        CopyOnSelect::None,
        "nothing copies unless asked"
    );
    for (choice, selection, clipboard) in [
        (CopyOnSelect::None, false, false),
        (CopyOnSelect::Selection, true, false),
        (CopyOnSelect::Clipboard, false, true),
        (CopyOnSelect::Both, true, true),
    ] {
        assert_eq!(
            (choice.selection(), choice.clipboard()),
            (selection, clipboard),
            "{choice:?}"
        );
    }
}

#[test]
fn the_middle_button_does_what_its_choice_says() {
    let parsed = |written: &str| {
        serde_json::from_str::<Settings>(written).map(|settings| settings.middle_click)
    };
    assert_eq!(
        Settings::default().middle_click,
        MiddleClick::Selection,
        "the selection, as X11 pastes it"
    );
    assert_eq!(
        parsed(r#"{"middle_click":"nothing"}"#).expect("a choice"),
        MiddleClick::Nothing
    );
    assert!(
        parsed(r#"{"middle_click":"paste"}"#).is_err(),
        "a choice no one offers is refused"
    );
}

#[test]
fn kept_sessions_round_trip_and_check_their_places() {
    let sessions = vec![
        KeptSession {
            folder: "/tmp".into(),
            title: Some("build".into()),
            accent: Some(Accent::Amber),
            pinned: true,
        },
        KeptSession {
            folder: "/".into(),
            ..Default::default()
        },
    ];
    let settings = Settings {
        sessions: sessions.clone(),
        active_session: 1,
        ..Settings::default()
    };
    settings.validate().expect("two sessions, the second shown");
    let text = serde_json::to_string(&settings).expect("the settings write");
    let read: Settings = serde_json::from_str(&text).expect("the settings read");
    assert_eq!(read.sessions, sessions);
    assert_eq!(read.active_session, 1);
    let past = Settings {
        active_session: 2,
        ..settings.clone()
    };
    let error = past.validate().expect_err("there is no third session");
    assert_eq!(
        error.to_string(),
        "active_session is 2, but 2 sessions are kept"
    );
    let nameless = Settings {
        sessions: vec![KeptSession::default()],
        active_session: 0,
        ..Settings::default()
    };
    let error = nameless.validate().expect_err("no folder names no session");
    assert_eq!(error.to_string(), "sessions holds a session with no folder");
}

#[test]
fn a_file_without_sessions_keeps_none() {
    let read: Settings = serde_json::from_str(r#"{"shell":""}"#).expect("an old file reads");
    assert!(read.sessions.is_empty());
    assert_eq!(read.active_session, 0);
}

#[test]
fn a_program_may_resize_the_window_only_when_the_settings_say() {
    let settings = Settings::default();
    assert!(
        !settings.window_resize,
        "off, as Ghostty's vt-window-resize-allowed"
    );
    let mut file = serde_json::to_value(&settings).expect("a settings file");
    file["window_resize"] = serde_json::json!(true);
    let read: Settings = serde_json::from_value(file).expect("a settings file");
    assert!(read.window_resize);
}
