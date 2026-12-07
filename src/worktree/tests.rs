//! The folder a work tree takes.

use std::path::Path;

use super::default_folder;

#[test]
fn a_branch_takes_a_folder_beside_the_repository() {
    let root = Path::new("/Users/ely/Project/TermiNai");
    assert_eq!(
        default_folder(root, "feature/login"),
        "/Users/ely/Project/TermiNai-feature-login"
    );
    assert_eq!(
        default_folder(root, "fix"),
        "/Users/ely/Project/TermiNai-fix"
    );
}

#[test]
fn an_empty_branch_names_no_folder() {
    assert_eq!(default_folder(Path::new("/tmp/repo"), ""), "");
}
