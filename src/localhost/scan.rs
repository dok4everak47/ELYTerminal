//! The listening servers `lsof` names, their folders, and the projects they belong to.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::ports::parse::Entry;

/// One listening server, with the folder its process runs in when `lsof` names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Server {
    pub port: u16,
    pub pid: u32,
    pub command: String,
    pub folder: Option<PathBuf>,
}

/// One project's servers: a folder, and what listens from inside it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    pub name: String,
    pub folder: Option<PathBuf>,
    pub servers: Vec<Server>,
}

/// Reads `lsof -a -d cwd -Fn -p PIDS`: a `p` line names the process, the `n` after it its folder.
pub fn cwds(output: &str) -> BTreeMap<u32, PathBuf> {
    let mut out = BTreeMap::new();
    let mut pid: Option<u32> = None;
    for line in output.lines() {
        let mut chars = line.chars();
        let Some(tag) = chars.next() else { continue };
        let value = chars.as_str();
        match tag {
            'p' => pid = value.parse().ok(),
            'n' => {
                if let Some(pid) = pid {
                    out.insert(pid, PathBuf::from(value));
                }
            }
            _ => {}
        }
    }
    out
}

/// Joins the listening table to the folders, in port order.
pub fn servers(entries: &[Entry], cwds: &BTreeMap<u32, PathBuf>) -> Vec<Server> {
    entries
        .iter()
        .map(|entry| Server {
            port: entry.port,
            pid: entry.pid,
            command: entry.command.clone(),
            folder: cwds.get(&entry.pid).cloned(),
        })
        .collect()
}

/// A folder's name, the last part of its path; none when the process named no folder.
pub fn name(folder: Option<&Path>) -> String {
    folder
        .and_then(Path::file_name)
        .map(|part| part.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Not in a folder".to_string())
}

/// Groups the servers by folder, folders named first in order, the unnamed ones last.
pub fn projects(servers: &[Server]) -> Vec<Project> {
    let mut out: Vec<Project> = Vec::new();
    for server in servers {
        let (key, name) = match &server.folder {
            Some(folder) => (Some(folder.clone()), name(Some(folder))),
            None => (None, name(None)),
        };
        match out.iter_mut().find(|project| project.folder == key) {
            Some(project) => project.servers.push(server.clone()),
            None => out.push(Project {
                name,
                folder: key,
                servers: vec![server.clone()],
            }),
        }
    }
    for project in &mut out {
        project
            .servers
            .sort_by_key(|server| (server.port, server.pid));
    }
    out.sort_by(|a, b| match (&a.folder, &b.folder) {
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        _ => a.name.cmp(&b.name),
    });
    out
}

/// The address a row opens.
pub fn url(port: u16) -> String {
    format!("http://localhost:{port}")
}
