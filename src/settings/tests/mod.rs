//! The settings' checks, apart from the model they check.

use super::*;
use crate::sessions::Accent;

mod faces;
mod image;
mod programs;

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
fn a_nan_is_out_of_range() {
    let settings = Settings {
        font_size: f32::NAN,
        ..Settings::default()
    };
    assert!(settings.validate().is_err());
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
            ..Default::default()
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

#[test]
fn a_folder_keeps_the_command_its_session_ran() {
    let mut settings = Settings::default();
    assert_eq!(settings.command_for("/tmp/project"), None);
    settings.remember_command("/tmp/project", "claude");
    assert_eq!(settings.command_for("/tmp/project"), Some("claude"));
    settings.remember_command("/tmp/project", "  codex  ");
    assert_eq!(settings.command_for("/tmp/project"), Some("codex"));
    settings.remember_command("/tmp/project", "");
    assert_eq!(settings.command_for("/tmp/project"), None);
    settings.remember_command("/tmp/other", "   ");
    assert_eq!(settings.command_for("/tmp/other"), None);
    settings.remember_command("project", "claude");
    let error = settings
        .validate()
        .expect_err("a relative folder names none");
    assert!(error.to_string().contains("not a full path"), "{error}");
}

#[test]
fn a_settings_file_keeps_each_folders_command() {
    let mut settings = Settings::default();
    settings.remember_command("/tmp/project", "claude");
    let file = serde_json::to_value(&settings).expect("a settings file");
    let read: Settings = serde_json::from_value(file).expect("a settings file");
    assert_eq!(read.command_for("/tmp/project"), Some("claude"));
    let mut old = serde_json::to_value(Settings::default()).expect("a settings file");
    old.as_object_mut()
        .expect("a settings object")
        .remove("session_commands");
    let read: Settings = serde_json::from_value(old).expect("a settings file from before");
    assert!(read.session_commands.is_empty());
}

#[test]
fn a_kept_session_keeps_its_resume() {
    let resume = crate::term::resume::Report {
        pid: 1,
        argv: vec!["claude".into(), "--resume".into()],
        cwd: Some("/tmp".into()),
    };
    let settings = Settings {
        sessions: vec![KeptSession {
            folder: "/tmp".into(),
            resume: Some(resume.clone()),
            ..Default::default()
        }],
        ..Settings::default()
    };
    settings.validate().expect("a resume");
    let file = serde_json::to_value(&settings).expect("a settings file");
    let read: Settings = serde_json::from_value(file).expect("a settings file");
    assert_eq!(read.sessions[0].resume, Some(resume));
}

#[test]
fn a_resume_without_a_program_is_refused() {
    let resume = crate::term::resume::Report {
        pid: 1,
        argv: Vec::new(),
        cwd: None,
    };
    let settings = Settings {
        sessions: vec![KeptSession {
            folder: "/tmp".into(),
            resume: Some(resume),
            ..Default::default()
        }],
        ..Settings::default()
    };
    let error = settings.validate().expect_err("an empty argv");
    assert!(
        format!("{error:#}").contains("names no program"),
        "{error:#}"
    );
}
