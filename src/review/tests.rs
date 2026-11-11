//! Tests for the review panel's checkpoint list.

use std::path::Path;

use super::{Checkpoint, MAX, listed, plan, push};

fn checkpoint(tree: &str) -> Checkpoint {
    Checkpoint {
        tree: tree.to_string(),
        at: std::time::Instant::now(),
        title: "refactor the parser".to_string(),
    }
}

#[test]
fn a_checkpoint_joins_its_folder_newest_last() {
    let mut kept = Vec::new();
    push(
        &mut kept,
        Path::new("/tmp/x"),
        checkpoint("a".repeat(40).as_str()),
    );
    push(
        &mut kept,
        Path::new("/tmp/y"),
        checkpoint("b".repeat(40).as_str()),
    );
    push(
        &mut kept,
        Path::new("/tmp/x"),
        checkpoint("c".repeat(40).as_str()),
    );
    let x = listed(&kept, Path::new("/tmp/x"));
    assert_eq!(x.len(), 2);
    assert_eq!(x[0].tree[..1].to_string(), "c", "newest first");
}

#[test]
fn a_tree_unchanged_since_the_last_checkpoint_stands_in() {
    let mut kept = Vec::new();
    let tree = "d".repeat(40);
    push(&mut kept, Path::new("/tmp/x"), checkpoint(&tree));
    push(&mut kept, Path::new("/tmp/x"), checkpoint(&tree));
    assert_eq!(listed(&kept, Path::new("/tmp/x")).len(), 1);
}

#[test]
fn only_the_folder_newest_checkpoint_guards_the_duplicate() {
    let mut kept = Vec::new();
    let tree = "d".repeat(40);
    push(&mut kept, Path::new("/tmp/x"), checkpoint(&tree));
    push(&mut kept, Path::new("/tmp/y"), checkpoint(&tree));
    push(&mut kept, Path::new("/tmp/x"), checkpoint(&tree));
    assert_eq!(listed(&kept, Path::new("/tmp/x")).len(), 1);
    assert_eq!(listed(&kept, Path::new("/tmp/y")).len(), 1);
}

#[test]
fn past_the_cap_the_folder_oldest_goes() {
    let mut kept = Vec::new();
    for n in 0..MAX + 5 {
        push(
            &mut kept,
            Path::new("/tmp/x"),
            checkpoint(&format!("{:040}", n)),
        );
    }
    let x = listed(&kept, Path::new("/tmp/x"));
    assert_eq!(x.len(), MAX);
    assert_eq!(x[0].tree, format!("{:040}", MAX + 4), "the newest stays");
    assert_eq!(
        x.last().unwrap().tree,
        format!("{:040}", 5),
        "the oldest five went"
    );
}

#[test]
fn a_name_status_line_says_what_a_restore_rewrites() {
    let plan = plan::read("M\tsrc/main.rs\nD\told.txt\nA\tnew.txt\n");
    assert_eq!(plan.restored, vec!["src/main.rs", "old.txt"]);
    assert_eq!(plan.newer, vec!["new.txt"]);
    assert_eq!(plan.count(), 2);
    assert!(!plan.nothing_to_do());
}

#[test]
fn an_empty_table_changes_nothing() {
    let plan = plan::read("");
    assert!(plan.nothing_to_do());
    assert_eq!(plan.count(), 0);
    assert!(plan.newer.is_empty());
}

#[test]
fn a_rename_counts_its_old_path() {
    let plan = plan::read("R100\told/name.rs\tnew/name.rs\n");
    assert_eq!(plan.restored, vec!["old/name.rs"]);
}

#[test]
fn a_converged_restore_leaves_only_the_newer_files() {
    let plan = plan::read("M\tsrc/main.rs\nA\tnew.txt\n");
    assert!(plan::converged("new.txt\n", &plan));
    assert!(!plan::converged("new.txt\nsrc/main.rs\n", &plan));
    assert!(plan::converged("", &plan));
}

#[test]
fn the_question_names_the_counts_and_the_newer_files() {
    let one = plan::read("M\ta.rs\n");
    assert!(plan::question(&one).contains("1 file back"));
    let two = plan::read("M\ta.rs\nM\tb.rs\nA\tc.rs\n");
    let asked = plan::question(&two);
    assert!(asked.contains("2 files"), "{asked}");
    assert!(asked.contains("1 file newer"), "{asked}");
    assert!(plan::question(&plan::read("")).contains("already matches"));
}

#[test]
fn the_preview_lists_the_paths_and_cuts_a_long_list() {
    let plan = plan::read("M\ta.rs\nM\tb.rs\n");
    assert_eq!(plan::preview(&plan, 12), "a.rs\nb.rs");
    let cut = plan::preview(&plan, 1);
    assert_eq!(cut, "a.rs\n…");
}
