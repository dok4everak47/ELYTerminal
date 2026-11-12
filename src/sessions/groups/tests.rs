use super::*;

/// A session's work tree, and the branch it reported, as a group is keyed.
fn key(root: &'static str, branch: Option<&'static str>) -> Key<'static> {
    Key {
        root: Path::new(root),
        branch,
    }
}

#[test]
fn sessions_of_one_work_tree_stand_under_its_header() {
    let keys = [
        key("/w/ely", Some("main")),
        key("/w/other", Some("dev")),
        key("/w/ely", Some("main")),
    ];
    assert_eq!(
        groups(&keys),
        vec![
            Group {
                root: PathBuf::from("/w/ely"),
                name: "ely".into(),
                branch: Some("main".into()),
                sessions: vec![0, 2],
            },
            Group {
                root: PathBuf::from("/w/other"),
                name: "other".into(),
                branch: Some("dev".into()),
                sessions: vec![1],
            },
        ]
    );
    assert_eq!(flattened(&keys), [0, 2, 1], "each group's rows together");
}

#[test]
fn two_work_trees_of_one_repository_are_two_groups() {
    // The repository is shared and the work trees are not: each names its own folder and branch.
    let keys = [
        key("/w/llm", Some("main")),
        key("/w/llm-feature", Some("feature")),
    ];
    let groups = groups(&keys);
    assert_eq!(groups.len(), 2, "a work tree, a group");
    assert_eq!(groups[0].name, "llm");
    assert_eq!(groups[1].name, "llm-feature");
    assert_eq!(groups[0].branch.as_deref(), Some("main"));
    assert_eq!(groups[1].branch.as_deref(), Some("feature"));
}

#[test]
fn a_group_named_like_its_repository_is_told_apart_by_its_branch() {
    // Two work trees may share a folder name; their branches still separate them, and so do their roots.
    let keys = [
        key("/w/one/app", Some("main")),
        key("/w/two/app", Some("feature")),
    ];
    let groups = groups(&keys);
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].name, groups[1].name);
    assert_ne!(groups[0].branch, groups[1].branch);
}

#[test]
fn a_folder_outside_git_is_a_work_tree_of_its_own() {
    let keys = [
        key("/w/notes", None),
        key("/w/notes", None),
        key("/w/other", None),
    ];
    let groups = groups(&keys);
    assert_eq!(groups[0].sessions, vec![0, 1]);
    assert_eq!(groups[0].branch, None, "nothing to name as a branch");
    assert_eq!(groups[1].sessions, vec![2]);
}

#[test]
fn a_work_tree_numbers_its_own_sessions_from_one() {
    let keys = [
        key("/w/a", None),
        key("/w/b", None),
        key("/w/a", None),
        key("/w/b", None),
    ];
    let groups = groups(&keys);
    assert_eq!(groups[0].sessions, vec![0, 2], "a names its own from 1");
    assert_eq!(groups[1].sessions, vec![1, 3], "b names its own from 1 too");
    assert_ne!(
        groups[1].sessions[1], 2,
        "not the place the column draws third"
    );
}

#[test]
fn a_closed_session_gives_its_place_to_the_one_after_it() {
    let keys = [key("/w/a", None), key("/w/a", None), key("/w/a", None)];
    assert_eq!(groups(&keys)[0].sessions, vec![0, 1, 2]);
    let after = [keys[0], keys[2]];
    assert_eq!(
        groups(&after)[0].sessions,
        vec![0, 1],
        "the third takes the second's place"
    );
}

#[test]
fn a_group_names_the_first_branch_its_sessions_report() {
    let keys = [key("/w/ely", None), key("/w/ely", Some("main"))];
    assert_eq!(groups(&keys)[0].branch.as_deref(), Some("main"));
}

#[test]
fn a_work_tree_s_sessions_group_where_its_first_one_stood() {
    let keys = [key("/w/a", None), key("/w/b", None), key("/w/a", None)];
    let groups = groups(&keys);
    assert_eq!(groups[0].root, PathBuf::from("/w/a"));
    assert_eq!(groups[1].root, PathBuf::from("/w/b"));
    assert_eq!(flattened(&keys), [0, 2, 1]);
}

#[test]
fn a_move_swaps_the_line_above_or_below_and_never_leaves_its_work_tree() {
    let a = key("/w/a", None);
    let keys = [a, key("/w/b", None), a];
    assert_eq!(flattened(&keys), [0, 2, 1], "a group's rows stand together");
    assert_eq!(neighbour(&keys, 2, -1), Some(0), "A2 rises past A0");
    assert_eq!(neighbour(&keys, 0, 1), Some(2), "A0 falls past A2");
    assert_eq!(neighbour(&keys, 1, -1), None, "a group of one stands alone");
    assert_eq!(neighbour(&keys, 2, 1), None, "A2 ends its group");
    let lone = [a, key("/w/b", None)];
    assert_eq!(neighbour(&lone, 1, -1), None, "another work tree is a wall");
    assert_eq!(neighbour(&lone, 0, 1), None, "either way");
}

#[test]
fn a_workspace_s_name_shows_each_control_character_as_its_picture() {
    assert_eq!(name(Path::new("/w/a\nb")), "a␊b");
    assert_eq!(name(Path::new("/")), "/");
}

#[test]
fn a_header_counts_each_state_where_it_stands_then_the_agents() {
    assert_eq!(
        said([2, 1, 0, 0], 0, 0, 0, 0).join(" · "),
        "2 working · 1 waiting"
    );
    assert_eq!(
        said([0, 0, 3, 1], 1, 0, 0, 0).join(" · "),
        "3 done · 1 failed · 1 agent"
    );
    assert_eq!(said([0, 0, 0, 0], 2, 0, 0, 0).join(" · "), "2 agents");
    assert!(said([0, 0, 0, 0], 0, 0, 0, 0).is_empty());
}

#[test]
fn a_header_names_its_branch_s_lead_and_lag_on_its_upstream() {
    assert_eq!(said([0, 0, 0, 0], 0, 3, 1, 0).join(" · "), "↑3/↓1");
    assert_eq!(said([1, 0, 0, 0], 0, 0, 0, 0).join(" · "), "1 working");
}

#[test]
fn a_header_says_how_many_edit_one_file() {
    assert_eq!(
        said([0, 0, 0, 0], 0, 0, 0, 2).join(" · "),
        "2 editing same file"
    );
    assert_eq!(
        said([1, 0, 0, 0], 0, 0, 0, 3).join(" · "),
        "1 working · 3 editing same file",
        "the flag comes last"
    );
    assert_eq!(
        said([0, 0, 0, 0], 0, 0, 0, 1).join(" · "),
        "1 editing same file"
    );
}

/// A folder and the files it changed, as `shared` reads them; no read has no set.
fn folder(path: &str, names: Option<&[&str]>) -> (PathBuf, Option<HashSet<PathBuf>>) {
    (
        PathBuf::from(path),
        names.map(|names| names.iter().map(PathBuf::from).collect()),
    )
}

#[test]
fn one_folder_named_by_two_spellings_is_no_clash() {
    // Two sessions may name one folder apart; their sets hold the same real paths, so they are one folder, not two whose changes meet.
    let root = std::env::temp_dir().join(format!("terminai-clash-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("a folder");
    let read = std::fs::canonicalize(&root).expect("the folder's real path");
    let files = HashSet::from([read.join("main.rs")]);
    let folders = [
        (root.as_path(), Some(&files)),
        (read.as_path(), Some(&files)),
    ];
    if root == read {
        return; // This system has no second spelling to try.
    }
    assert!(
        shared(&folders, &[0, 1]).is_empty(),
        "one folder by two spellings is one folder"
    );
    std::fs::remove_dir(&root).ok();
}

/// `folders` as `shared` reads it.
fn as_read(
    folders: &[(PathBuf, Option<HashSet<PathBuf>>)],
) -> Vec<(&Path, Option<&HashSet<PathBuf>>)> {
    folders
        .iter()
        .map(|(path, files)| (path.as_path(), files.as_ref()))
        .collect()
}

#[test]
fn two_folders_editing_one_file_are_both_flagged() {
    let folders = vec![
        folder("/w/ely/src", Some(&["main.rs", "own.txt"])),
        folder("/w/ely/lib", Some(&["main.rs", "other.txt"])),
    ];
    assert_eq!(shared(&as_read(&folders), &[0, 1]), HashSet::from([0, 1]));
}

#[test]
fn two_sessions_in_one_folder_are_no_clash() {
    // Git names a folder's changes, not a shell's: one folder's set is shared by construction, so sessions sitting together are never flagged against each other.
    let folders = vec![
        folder("/w/ely", Some(&["main.rs", "lib.rs"])),
        folder("/w/ely", Some(&["main.rs", "lib.rs"])),
    ];
    assert!(
        shared(&as_read(&folders), &[0, 1]).is_empty(),
        "one folder, one set"
    );
}

#[test]
fn a_file_only_one_folder_names_flags_nothing() {
    let folders = vec![
        folder("/w/ely/src", Some(&["a.txt"])),
        folder("/w/ely/lib", Some(&["b.txt"])),
    ];
    assert!(shared(&as_read(&folders), &[0, 1]).is_empty());
}

#[test]
fn a_folder_never_read_flags_nothing() {
    let folders = vec![
        folder("/w/ely/src", None),
        folder("/w/ely/lib", Some(&["a.txt"])),
    ];
    assert!(
        shared(&as_read(&folders), &[0, 1]).is_empty(),
        "an unread folder is no clash"
    );
}

#[test]
fn a_group_names_only_the_sessions_it_holds() {
    // Session 2 shares a file with 0 but stands in no group with it.
    let folders = vec![
        folder("/w/ely/src", Some(&["shared.txt"])),
        folder("/w/ely/lib", Some(&["own.txt"])),
        folder("/w/ely/src", Some(&["shared.txt"])),
    ];
    assert_eq!(shared(&as_read(&folders), &[0, 1]), HashSet::new());
}

#[test]
fn every_session_of_a_folder_that_meets_another_is_named() {
    // Two sessions in src, one in lib: all three stand in folders whose sets meet, so all three are flagged, not one of src's pair alone.
    let folders = vec![
        folder("/w/ely/src", Some(&["main.rs"])),
        folder("/w/ely/src", Some(&["main.rs"])),
        folder("/w/ely/lib", Some(&["main.rs"])),
    ];
    assert_eq!(
        shared(&as_read(&folders), &[0, 1, 2]),
        HashSet::from([0, 1, 2])
    );
}

#[test]
fn three_folders_meeting_in_two_files_are_all_flagged() {
    let folders = vec![
        folder("/w/ely/a", Some(&["one.txt", "two.txt"])),
        folder("/w/ely/b", Some(&["two.txt"])),
        folder("/w/ely/c", Some(&["one.txt"])),
    ];
    assert_eq!(
        shared(&as_read(&folders), &[0, 1, 2]),
        HashSet::from([0, 1, 2])
    );
}

#[test]
fn two_work_trees_editing_one_relative_file_do_not_clash() {
    // The files are absolute, as git reads them, so one path in each work tree stays two files.
    let folders = vec![
        folder("/w/ely/src", Some(&["/w/ely/src/main.rs"])),
        folder("/w/ely-topic/src", Some(&["/w/ely-topic/src/main.rs"])),
    ];
    assert!(
        shared(&as_read(&folders), &[0, 1]).is_empty(),
        "one name, two files"
    );
}
