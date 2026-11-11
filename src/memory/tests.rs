//! Tests for the memory panel's note parsing and folder encoding.

use std::path::Path;

use super::encoded;
use super::parse;

#[test]
fn a_claude_header_gives_the_title_summary_kind_and_body() {
    let raw = "---\nname: prefers tabs\ndescription: tabs over spaces in every edit\ntype: feedback\n---\nUse tabs, never spaces.\n";
    let (title, summary, kind, body) = parse(raw, "fallback");
    assert_eq!(title, "prefers tabs");
    assert_eq!(summary, "tabs over spaces in every edit");
    assert_eq!(kind, "feedback");
    assert_eq!(body, "Use tabs, never spaces.\n");
}

#[test]
fn a_header_missing_fields_falls_back_by_field() {
    let raw = "---\nname: quiet rule\n---\nKeep it short.\n";
    let (title, summary, kind, _) = parse(raw, "the file");
    assert_eq!(title, "quiet rule");
    assert_eq!(summary, "");
    assert_eq!(kind, "note");
}

#[test]
fn a_note_without_a_header_takes_the_first_heading_and_line() {
    let raw = "# House rules\n\nNo force pushes.\nTests run in CI.\n";
    let (title, summary, kind, body) = parse(raw, "fallback");
    assert_eq!(title, "House rules");
    assert_eq!(summary, "No force pushes.");
    assert_eq!(kind, "note");
    assert_eq!(body, raw);
}

#[test]
fn a_bare_file_takes_the_fallback_title() {
    let (title, _, _, _) = parse("just a line\n", "AGENTS.md");
    assert_eq!(title, "AGENTS.md");
}

#[test]
fn an_open_header_leaves_the_note_whole() {
    let raw = "---\nname: never closed\n";
    let (title, _, _, body) = parse(raw, "fallback");
    assert_eq!(title, "fallback");
    assert_eq!(body, raw);
}

#[test]
fn the_projects_folder_encodes_the_path_with_dashes() {
    assert_eq!(encoded(Path::new("/Users/dok/my-app")), "-Users-dok-my-app");
    assert_eq!(encoded(Path::new("relative/x")), "relative-x");
}
