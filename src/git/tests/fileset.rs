use super::*;

#[test]
fn a_changed_file_set_names_the_files_whole_and_real() {
    let root = repository("git-file-set");
    write(&root, "kept.txt", "kept\n");
    write(&root, "src/main.rs", "fn main() {}\n");
    prepare(&root, &["add", "."]);
    prepare(&root, &["commit", "-qm", "first"]);
    write(&root, "src/main.rs", "fn main() { }\n");
    write(&root, "src/new.rs", "new\n");

    let real = |path: &Path| fs::canonicalize(path).expect("a real path");
    let set = changes_file_set(&root)
        .expect("a read")
        .expect("a work tree");
    assert_eq!(
        set,
        HashSet::from([
            real(&root).join("src/main.rs"),
            real(&root).join("src/new.rs")
        ]),
        "the changed files, under the folder's real path"
    );
    // From a folder under the root, the same file keeps the path the root's read gives it.
    let inner = changes_file_set(&root.join("src"))
        .expect("a read")
        .expect("a work tree");
    assert!(
        inner.contains(&real(&root).join("src/main.rs")),
        "a folder under it names the same file: {inner:?}"
    );
    assert_eq!(
        changes_file_set(&folder("git-file-set-none")).expect("a read"),
        None
    );
}

#[test]
fn a_folder_named_by_another_spelling_shares_the_files_it_names() {
    // Two sessions may name one folder apart; both reads must give the same paths, or a file both are editing is no clash.
    let root = repository("git-file-set-alias");
    write(&root, "main.rs", "fn main() {}\n");
    prepare(&root, &["add", "."]);
    prepare(&root, &["commit", "-qm", "first"]);
    write(&root, "main.rs", "fn main() { }\n");

    let real = fs::canonicalize(&root).expect("the root's real path");
    let alias = env::temp_dir().join(format!("elyterminal-file-set-alias-{}", std::process::id()));
    let _ = fs::remove_file(&alias);
    let _ = fs::remove_dir_all(&alias);
    std::os::unix::fs::symlink(&real, &alias).expect("a link to the work tree");
    let named = changes_file_set(&alias)
        .expect("a read")
        .expect("a work tree");
    assert_eq!(
        named,
        HashSet::from([real.join("main.rs")]),
        "the link and the folder it points at name one file"
    );
}

#[test]
fn a_file_gone_since_git_named_it_stays_in_the_set() {
    // A deleted file has no real path of its own, but git names it and the folders that deleted it are still editing one file; canonicalizing each file would have dropped it, and the clash with it.
    let root = repository("git-file-set-gone");
    write(&root, "gone.txt", "text\n");
    write(&root, "kept.txt", "kept\n");
    prepare(&root, &["add", "."]);
    prepare(&root, &["commit", "-qm", "first"]);
    fs::remove_file(root.join("gone.txt")).expect("a removal");

    let real = fs::canonicalize(&root).expect("the root's real path");
    let set = changes_file_set(&root)
        .expect("a read")
        .expect("a work tree");
    assert_eq!(set, HashSet::from([real.join("gone.txt")]));
}
