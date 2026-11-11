//! What a folder sets up: the version files tools read and the variables `.envrc` exports.

use std::path::{Path, PathBuf};

/// A tool a version file names, and what it asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tool {
    pub name: String,
    pub requested: String,
    pub source: PathBuf,
}

/// A variable a file exports; only its name, never its value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variable {
    pub name: String,
    pub source: PathBuf,
}

/// The folder's part of the environment window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Environment {
    pub tools: Vec<Tool>,
    pub variables: Vec<Variable>,
    /// The files that named a tool, oldest first, for the header.
    pub sources: Vec<PathBuf>,
}

/// The version files other tools read, and the tool each one names.
pub const VERSION_FILES: &[(&str, &str)] = &[
    (".nvmrc", "node"),
    (".node-version", "node"),
    (".python-version", "python"),
    (".ruby-version", "ruby"),
    (".go-version", "go"),
    (".java-version", "java"),
    (".bun-version", "bun"),
    (".terraform-version", "terraform"),
];

/// The mise/asdf config files a folder may hold.
pub const CONFIG_FILES: &[&str] = &["mise.toml", ".mise.toml", ".tool-versions"];

/// Reads a single-line version file; the first non-empty line, its `v` prefix dropped.
pub fn requested(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'))
        .unwrap_or_default()
        .trim_start_matches('v')
        .to_string()
}

/// Parses `.tool-versions`: one `tool version [version…]` per line, comments and blanks passed by.
pub fn tool_versions(text: &str, source: &Path) -> Vec<Tool> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(name) = parts.next() else { continue };
        let Some(version) = parts.next() else {
            continue;
        };
        let tool = Tool {
            name: name.to_string(),
            requested: version.trim_start_matches('v').to_string(),
            source: source.to_path_buf(),
        };
        if !out.iter().any(|kept: &Tool| kept.name == tool.name) {
            out.push(tool);
        }
    }
    out
}

/// Parses a TOML mise config's `[tools]` table, names and their string values.
pub fn mise_tools(text: &str, source: &Path) -> Vec<Tool> {
    let mut out = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            inside = line == "[tools]";
            continue;
        }
        if !inside || line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        let name = name.trim().trim_matches('"').to_string();
        let value = value.trim().trim_matches('"').trim_matches('\'');
        if name.is_empty() || value.is_empty() {
            continue;
        }
        let tool = Tool {
            name,
            requested: value.to_string(),
            source: source.to_path_buf(),
        };
        if !out.iter().any(|kept: &Tool| kept.name == tool.name) {
            out.push(tool);
        }
    }
    out
}

/// The names a `.envrc` exports, straight from the file; nothing is run.
pub fn exported(text: &str, source: &Path) -> Vec<Variable> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        let rest = line
            .strip_prefix("export ")
            .or_else(|| line.strip_prefix("export\t"))
            .unwrap_or("");
        let Some((name, _)) = rest.split_once('=') else {
            continue;
        };
        let name = name.trim();
        if name.is_empty()
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || name.as_bytes()[0].is_ascii_digit()
        {
            continue;
        }
        let variable = Variable {
            name: name.to_string(),
            source: source.to_path_buf(),
        };
        if !out.iter().any(|kept: &Variable| kept.name == variable.name) {
            out.push(variable);
        }
    }
    out
}

/// Adds a tool, the first file to name it winning; returns true when it joined.
pub fn add_tool(tools: &mut Vec<Tool>, tool: Tool) -> bool {
    if tools.iter().any(|kept| kept.name == tool.name) {
        return false;
    }
    tools.push(tool);
    true
}

/// Adds a variable, the first file to name it winning.
pub fn add_variable(variables: &mut Vec<Variable>, variable: Variable) {
    if !variables.iter().any(|kept| kept.name == variable.name) {
        variables.push(variable);
    }
}

/// Finds `file` in `folder` or its parents, up to and including the home folder.
pub fn nearest(folder: &Path, file: &str) -> Option<PathBuf> {
    let home = dirs::home_dir();
    let mut at = Some(folder);
    while let Some(dir) = at {
        let path = dir.join(file);
        if path.is_file() {
            return Some(path);
        }
        at = dir.parent();
        if home.as_deref().is_some_and(|home| dir == home) {
            break;
        }
    }
    None
}

/// Reads everything about `folder` that lives in files; no tool is run.
pub fn probe(folder: &Path) -> Environment {
    let mut out = Environment::default();
    if !folder.is_dir() {
        return out;
    }
    for &(file, tool) in VERSION_FILES {
        if let Some(path) = nearest(folder, file) {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            let value = requested(&text);
            if !value.is_empty()
                && add_tool(
                    &mut out.tools,
                    Tool {
                        name: tool.to_string(),
                        requested: value,
                        source: path.clone(),
                    },
                )
            {
                note(&mut out.sources, path);
            }
        }
    }
    for &file in CONFIG_FILES {
        if let Some(path) = nearest(folder, file) {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            let found = if file == ".tool-versions" {
                tool_versions(&text, &path)
            } else {
                mise_tools(&text, &path)
            };
            for tool in found {
                if add_tool(&mut out.tools, tool) {
                    note(&mut out.sources, path.clone());
                }
            }
        }
    }
    for file in [".envrc", ".env"] {
        if let Some(path) = nearest(folder, file) {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            for variable in exported(&text, &path) {
                add_variable(&mut out.variables, variable);
            }
            note(&mut out.sources, path);
        }
    }
    out
}

/// Keeps a source once, in the order it was seen.
fn note(sources: &mut Vec<PathBuf>, path: PathBuf) {
    if !sources.contains(&path) {
        sources.push(path);
    }
}
