//! OSC 7577 reports, their mac and the line they resume with.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};

use super::*;

const TOKEN: &str = "dummy-token-replace-me";

/// A report whose mac is right for `token`.
fn signed(prefix: &str, token: &str) -> Vec<u8> {
    let mut hasher = Sha256::new();
    hasher.update(prefix.as_bytes());
    hasher.update(b":");
    hasher.update(token.as_bytes());
    format!("{prefix}:mac={}", hex(&hasher.finalize())).into_bytes()
}

fn encoded(text: &str) -> String {
    STANDARD.encode(text)
}

#[test]
fn a_signed_report_reads_its_program_and_folder() {
    let prefix = format!(
        "pid=74877:time=1700000000:argv={},{}:cwd={}",
        encoded("claude"),
        encoded("--resume"),
        encoded("/Users/ely/Project")
    );
    let verified = verify(&signed(&prefix, TOKEN), TOKEN, 1_700_000_010).expect("a report");
    let Verified::Record(report) = verified else {
        panic!("a record, not a clear");
    };
    assert_eq!(report.pid, 74877);
    assert_eq!(report.argv, ["claude", "--resume"]);
    assert_eq!(report.cwd.as_deref(), Some("/Users/ely/Project"));
}

#[test]
fn a_mac_from_another_token_is_refused() {
    let prefix = "pid=1:time=1700000000:clear=1";
    let error =
        verify(&signed(prefix, "another-token"), TOKEN, 1_700_000_000).expect_err("a wrong mac");
    assert!(error.to_string().contains("mac"), "{error}");
}

#[test]
fn a_report_outside_the_window_is_refused() {
    let prefix = "pid=1:time=1700000000:clear=1";
    let error = verify(&signed(prefix, TOKEN), TOKEN, 1_700_000_061).expect_err("stale");
    assert!(error.to_string().contains("window"), "{error}");
}

#[test]
fn a_clear_report_needs_no_argv() {
    let prefix = "pid=1:time=1700000000:clear=1";
    assert_eq!(
        verify(&signed(prefix, TOKEN), TOKEN, 1_700_000_000).expect("clear"),
        Verified::Clear { pid: 1 }
    );
}

#[test]
fn a_command_quotes_each_word_for_its_shell() {
    let report = Report {
        pid: 1,
        argv: vec!["claude".into(), "--resume".into(), "a b".into()],
        cwd: Some("/Users/ely/Project".into()),
    };
    assert_eq!(
        command(&report, Quote::Posix),
        "cd /Users/ely/Project && claude --resume a\\ b"
    );
    assert_eq!(
        command(&report, Quote::PowerShell),
        "Set-Location -LiteralPath '/Users/ely/Project'; if ($?) { 'claude' '--resume' 'a b' }"
    );
}

#[test]
fn a_pid_past_a_process_number_is_refused() {
    let prefix = "pid=4294967295:time=1700000000:clear=1";
    let error = verify(&signed(prefix, TOKEN), TOKEN, 1_700_000_000).expect_err("a huge pid");
    assert!(error.to_string().contains("process number"), "{error}");
}

#[test]
fn a_control_character_in_an_argument_is_refused() {
    let prefix = format!("pid=1:time=1700000000:argv={}", encoded("claude\n--resume"));
    let error = verify(&signed(&prefix, TOKEN), TOKEN, 1_700_000_000).expect_err("a newline");
    assert!(error.to_string().contains("control"), "{error}");
}

#[test]
fn a_token_is_long_enough_and_from_the_protocol_s_alphabet() {
    let token = token().expect("a token");
    assert!((22..=64).contains(&token.len()), "{}", token.len());
    assert!(
        token
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
    );
}
