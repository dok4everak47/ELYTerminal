//! What a request means for the sessions open, against a table and a system a test answers for.

use super::Request;
use super::request::{Seat, Terminals, Why, pick, runs};

/// A system of this test's own: the processes that run, and the session each belongs to.
struct Fake {
    running: Vec<u32>,
    sessions: Vec<(u32, u32)>,
}

impl Terminals for Fake {
    fn alive(&self, pid: u32) -> bool {
        self.running.contains(&pid)
    }

    fn session_of(&self, pid: u32) -> Option<u32> {
        self.sessions
            .iter()
            .find(|(one, _)| *one == pid)
            .map(|(_, session)| *session)
    }
}

fn seats() -> Vec<Seat> {
    vec![
        Seat {
            pid: 100,
            tty: Some("/dev/ttys001".into()),
            folder: "/one".into(),
        },
        Seat {
            pid: 200,
            tty: Some("/dev/ttys002".into()),
            folder: "/two".into(),
        },
        Seat {
            pid: 300,
            tty: Some("/dev/ttys003".into()),
            folder: "/two".into(),
        },
    ]
}

fn system() -> Fake {
    Fake {
        running: vec![100, 200, 300, 555, 777],
        // 555 is an agent under the first session's shell; 777 belongs to a session that is not open.
        sessions: vec![(555, 100), (777, 700)],
    }
}

fn tty(at: &str) -> Request {
    Request {
        tty: Some(at.into()),
        ..Default::default()
    }
}

#[test]
fn a_terminal_names_its_session() {
    assert_eq!(pick(&tty("/dev/ttys002"), &seats(), &system()), Ok(1));
}

#[test]
fn a_terminal_no_session_holds_is_refused() {
    assert_eq!(
        pick(&tty("/dev/ttys009"), &seats(), &system()),
        Err(Why::NoSession)
    );
}

#[test]
fn a_table_without_terminals_says_so() {
    let bare: Vec<Seat> = seats()
        .into_iter()
        .map(|seat| Seat { tty: None, ..seat })
        .collect();
    assert_eq!(
        pick(&tty("/dev/ttys001"), &bare, &system()),
        Err(Why::NoTty)
    );
}

#[test]
fn a_recycled_terminal_whose_caller_is_gone_is_refused() {
    // ttys002 now belongs to a newer session; the pid the caller kept died with the old one.
    let request = Request {
        tty: Some("/dev/ttys002".into()),
        pid: Some(999),
        ..Default::default()
    };
    assert_eq!(pick(&request, &seats(), &system()), Err(Why::NoSession));
}

#[test]
fn a_recycled_terminal_whose_caller_is_another_session_is_refused() {
    let request = Request {
        tty: Some("/dev/ttys002".into()),
        pid: Some(555),
        ..Default::default()
    };
    assert_eq!(pick(&request, &seats(), &system()), Err(Why::NoSession));
}

#[test]
fn a_terminal_and_its_own_caller_agree() {
    let request = Request {
        tty: Some("/dev/ttys001".into()),
        pid: Some(555),
        ..Default::default()
    };
    assert_eq!(pick(&request, &seats(), &system()), Ok(0));
}

#[test]
fn a_program_names_the_session_it_runs_under() {
    let request = Request {
        pid: Some(555),
        ..Default::default()
    };
    assert_eq!(pick(&request, &seats(), &system()), Ok(0));
}

#[test]
fn a_program_names_its_own_session_first() {
    let request = Request {
        pid: Some(300),
        ..Default::default()
    };
    assert_eq!(pick(&request, &seats(), &system()), Ok(2));
}

#[test]
fn a_program_of_no_session_open_is_refused() {
    let request = Request {
        pid: Some(777),
        ..Default::default()
    };
    assert_eq!(pick(&request, &seats(), &system()), Err(Why::NoSession));
}

#[test]
fn a_folder_one_session_holds_is_shown() {
    let request = Request {
        folder: Some("/one".into()),
        ..Default::default()
    };
    assert_eq!(pick(&request, &seats(), &system()), Ok(0));
}

#[test]
fn a_folder_two_sessions_share_is_refused() {
    let request = Request {
        folder: Some("/two".into()),
        ..Default::default()
    };
    assert_eq!(pick(&request, &seats(), &system()), Err(Why::NoSession));
}

#[test]
fn a_request_that_names_nothing_is_bad_json() {
    assert_eq!(
        pick(&Request::default(), &seats(), &system()),
        Err(Why::BadJson)
    );
}

#[test]
fn a_line_the_app_does_not_read_is_bad_json() {
    assert!(
        serde_json::from_str::<Request>(r#"{"tty":"/dev/ttys001","shell":"/bin/zsh"}"#).is_err()
    );
    assert!(serde_json::from_str::<Request>("").is_err());
}

#[test]
fn a_list_asks_for_the_table_not_a_jump() {
    let request: Request = serde_json::from_str(r#"{"list":true}"#).expect("a list request");
    assert!(request.list);
    assert!(!request.empty());
}

#[test]
fn a_jump_is_written_as_the_line_a_caller_sends() {
    let request = Request {
        tty: Some("/dev/ttys004".into()),
        pid: Some(4711),
        ..Default::default()
    };
    assert_eq!(
        serde_json::to_string(&request).expect("a line"),
        r#"{"tty":"/dev/ttys004","pid":4711}"#
    );
}

#[test]
fn a_pid_that_names_no_process_is_a_bad_request() {
    for pid in [0, u32::MAX, i32::MAX as u32 + 1] {
        let request = Request {
            pid: Some(pid),
            ..Default::default()
        };
        assert_eq!(
            pick(&request, &seats(), &system()),
            Err(Why::BadJson),
            "pid {pid}"
        );
    }
    assert!(runs(1) && runs(i32::MAX as u32));
}

#[test]
fn a_folder_matches_its_real_path() {
    let root = std::env::temp_dir().join(format!("terminai-focus-folder-{}", std::process::id()));
    let at = root.join("one");
    std::fs::create_dir_all(&at).expect("a folder");
    let one = vec![Seat {
        pid: 100,
        tty: None,
        folder: at.clone(),
    }];
    // The same folder, named through the folder above it.
    let roundabout = format!("{}/./one", root.display());
    for named in [at.display().to_string(), roundabout] {
        let request = Request {
            folder: Some(named.clone()),
            ..Default::default()
        };
        assert_eq!(pick(&request, &one, &system()), Ok(0), "{named}");
    }
    std::fs::remove_dir_all(&root).expect("the folder goes");
}

#[test]
fn another_folder_is_refused() {
    let request = Request {
        folder: Some("/somewhere/else".into()),
        ..Default::default()
    };
    assert_eq!(pick(&request, &seats(), &system()), Err(Why::NoSession));
}

#[test]
fn a_terminal_and_an_impossible_pid_are_refused() {
    let request = Request {
        tty: Some("/dev/ttys001".into()),
        pid: Some(0),
        ..Default::default()
    };
    assert_eq!(pick(&request, &seats(), &system()), Err(Why::BadJson));
}
