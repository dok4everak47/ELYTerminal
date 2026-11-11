//! Finds the skills installed for the agents, and reads each `SKILL.md`'s header.

use std::path::{Path, PathBuf};

/// Where a skill was found, as the window groups them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Shared,
    Claude,
    Codex,
    Cursor,
    Hermes,
    Project,
}

impl Group {
    /// The heading the list shows.
    pub fn title(self) -> &'static str {
        match self {
            Self::Shared => "Shared skills",
            Self::Claude => "Claude Code",
            Self::Codex => "Codex",
            Self::Cursor => "Cursor",
            Self::Hermes => "Hermes",
            Self::Project => "This project",
        }
    }

    /// The order the groups stand in.
    pub fn rank(self) -> u8 {
        match self {
            Self::Project => 0,
            Self::Shared => 1,
            Self::Claude => 2,
            Self::Codex => 3,
            Self::Cursor => 4,
            Self::Hermes => 5,
        }
    }
}

/// One installed skill.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skill {
    pub name: String,
    pub summary: String,
    /// The folder that holds `SKILL.md`.
    pub folder: PathBuf,
    pub group: Group,
}

impl Skill {
    /// The file a press opens.
    pub fn file(&self) -> PathBuf {
        self.folder.join("SKILL.md")
    }
}

/// The home folders an agent reads skills from, in the order they are scanned.
pub const HOME_GROUPS: &[(&str, Group)] = &[
    (".agents/skills", Group::Shared),
    (".claude/skills", Group::Claude),
    (".codex/skills", Group::Codex),
    (".cursor/skills", Group::Cursor),
    (".hermes/skills", Group::Hermes),
];

/// The project folders an agent reads skills from.
pub const PROJECT_GROUPS: &[(&str, Group)] = &[
    (".agents/skills", Group::Project),
    (".claude/skills", Group::Project),
    (".codex/skills", Group::Project),
    (".cursor/skills", Group::Project),
    (".hermes/skills", Group::Project),
];

/// Reads a `SKILL.md`'s YAML frontmatter into its keys; a file without one gives no keys.
pub fn frontmatter(text: &str) -> Vec<(String, String)> {
    let mut lines = text.lines();
    if lines.next().is_none_or(|line| line.trim() != "---") {
        return Vec::new();
    }
    let mut out: Vec<(String, String)> = Vec::new();
    let mut last: Option<usize> = None;
    for line in lines {
        let trimmed = line.trim();
        if trimmed == "---" {
            break;
        }
        if line.starts_with(' ') || line.starts_with('\t') {
            if let Some(at) = last {
                let joined = format!("{} {}", out[at].1, trimmed);
                out[at].1 = joined.trim().to_string();
            }
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        let value = if [">", "|", ">-", "|-"].contains(&value) {
            ""
        } else {
            strip_quotes(value)
        };
        let key = key.trim().to_string();
        out.retain(|(kept, _)| *kept != key);
        out.push((key.clone(), value.to_string()));
        last = Some(out.len() - 1);
    }
    out
}

/// Drops a matched pair of quotes around a value.
fn strip_quotes(value: &str) -> &str {
    let bytes = value.as_bytes();
    if bytes.len() >= 2
        && (bytes[0] == b'"' || bytes[0] == b'\'')
        && bytes[0] == bytes[bytes.len() - 1]
    {
        &value[1..value.len() - 1]
    } else {
        value
    }
}

/// The value of `key`, the directory's name standing in for an empty one.
pub fn field(header: &[(String, String)], key: &str, fallback: &str) -> String {
    header
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.trim())
        .filter(|value| !value.is_empty())
        .unwrap_or(fallback)
        .to_string()
}

/// Makes a skill from a `SKILL.md`'s text; none when the folder holds no such file.
pub fn skill(folder: &Path, text: &str, group: Group) -> Option<Skill> {
    let header = frontmatter(text);
    let fallback = folder.file_name()?.to_string_lossy();
    let name = field(&header, "name", &fallback);
    let summary = field(&header, "description", "");
    Some(Skill {
        name,
        summary,
        folder: folder.to_path_buf(),
        group,
    })
}

/// Adds a skill, a folder seen before passing by; sorts by group then name.
pub fn collect(skills: &mut Vec<Skill>, found: Skill) {
    if skills.iter().any(|kept| kept.folder == found.folder) {
        return;
    }
    skills.push(found);
    skills.sort_by(|a, b| {
        (a.group.rank(), &a.name, &a.folder).cmp(&(b.group.rank(), &b.name, &b.folder))
    });
}

/// The skills whose name or summary holds `query`, case-insensitively.
pub fn search(skills: &[Skill], query: &str) -> Vec<Skill> {
    let needle = query.trim().to_lowercase();
    skills
        .iter()
        .filter(|skill| {
            needle.is_empty()
                || skill.name.to_lowercase().contains(&needle)
                || skill.summary.to_lowercase().contains(&needle)
        })
        .cloned()
        .collect()
}

/// Reads every skill folder under `parent`; nested folders are skills too, one level deep.
pub fn scan(parent: &Path, group: Group) -> Vec<Skill> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(parent) else {
        return out;
    };
    for entry in entries.flatten() {
        let folder = entry.path();
        if !folder.is_dir() {
            continue;
        }
        if let Ok(text) = std::fs::read_to_string(folder.join("SKILL.md"))
            && let Some(found) = skill(&folder, &text, group)
        {
            collect(&mut out, found);
        }
    }
    out
}
