//! Tests for grouping listening servers by the folder they run in.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::ports::parse::Entry;

use super::scan::{Server, cwds, name, projects, servers, url};

fn server(port: u16, pid: u32, folder: Option<&str>) -> Server {
    Server {
        port,
        pid,
        command: "node".to_string(),
        folder: folder.map(PathBuf::from),
    }
}

#[test]
fn cwd_lines_pair_each_process_with_its_folder() {
    let out = "p123\nfcwd\nn/Users/x/shop\np456\nfcwd\nn/Users/x/blog\n";
    let map = cwds(out);
    assert_eq!(map.len(), 2);
    assert_eq!(map[&123], PathBuf::from("/Users/x/shop"));
    assert_eq!(map[&456], PathBuf::from("/Users/x/blog"));
}

#[test]
fn a_folder_line_without_a_process_passes_by() {
    let out = "fcwd\nn/orphan\np1\nfcwd\nn/a\n";
    let map = cwds(out);
    assert_eq!(map.len(), 1);
    assert_eq!(map[&1], PathBuf::from("/a"));
}

#[test]
fn the_listening_table_takes_each_process_folder() {
    let entries = vec![
        Entry {
            port: 3000,
            pid: 1,
            command: "node".to_string(),
            container: false,
        },
        Entry {
            port: 5173,
            pid: 2,
            command: "vite".to_string(),
            container: false,
        },
    ];
    let mut map = BTreeMap::new();
    map.insert(1, PathBuf::from("/a/shop"));
    let joined = servers(&entries, &map);
    assert_eq!(joined.len(), 2);
    assert_eq!(joined[0].folder, Some(PathBuf::from("/a/shop")));
    assert_eq!(joined[1].folder, None);
}

#[test]
fn a_folder_is_named_by_its_last_part() {
    assert_eq!(name(Some(Path::new("/Users/x/shop"))), "shop");
    assert_eq!(name(None), "Not in a folder");
}

#[test]
fn servers_group_by_folder_with_the_unnamed_last() {
    let list = vec![
        server(5173, 2, None),
        server(3000, 1, Some("/a/blog")),
        server(8080, 3, Some("/a/blog")),
    ];
    let projects = projects(&list);
    assert_eq!(projects.len(), 2);
    assert_eq!(projects[0].name, "blog");
    assert_eq!(projects[0].servers.len(), 2);
    assert_eq!(projects[0].servers[0].port, 3000, "ports in order");
    assert_eq!(projects[1].name, "Not in a folder");
}

#[test]
fn a_row_opens_its_local_address() {
    assert_eq!(url(3000), "http://localhost:3000");
}
