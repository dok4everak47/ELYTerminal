//! What a block asks an agent.

use super::question;

#[test]
fn a_block_asks_about_its_command_and_status() {
    let line = question("cargo test", Some(101));
    assert_eq!(
        line,
        "The command `cargo test` exited with 101. Please find out why it failed."
    );
    assert!(question("cargo test", Some(0)).contains("exited with 0"));
    assert!(question("cargo test", None).contains("without a status"));
}

#[test]
fn a_line_break_in_a_command_becomes_a_space() {
    let line = question("echo one\necho two", Some(1));
    assert!(!line.contains('\n'), "{line}");
    assert!(line.contains("`echo one echo two`"), "{line}");
}
