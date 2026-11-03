//! The agent hooks: each agent's config or plugin names this program, which reports its state.

pub mod hermes;
pub mod hook;
#[cfg(test)]
mod tests;

use std::{
    env,
    ffi::OsStr,
    fs,
    io::{ErrorKind, Write as _},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context as _, bail};
use serde_json::{Value, json};

/// The program name a hook command names, whatever copy of the app wrote it.
const PROGRAM: &str = "terminai";
/// The name the program had before the app was renamed; its hooks still go out when ours go in.
const OLD_PROGRAM: &str = "elyterminal";

/// An agent whose hooks TermiNai installs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    Claude,
    Codex,
    Hermes,
}

impl Agent {
    pub const ALL: [Self; 3] = [Self::Claude, Self::Codex, Self::Hermes];

    pub fn name(self) -> &'static str {
        match self {
            Agent::Claude => "claude",
            Agent::Codex => "codex",
            Agent::Hermes => "hermes",
        }
    }

    /// How the settings name it.
    pub fn title(self) -> &'static str {
        match self {
            Agent::Claude => "Claude Code",
            Agent::Codex => "Codex",
            Agent::Hermes => "Hermes",
        }
    }

    /// The events its configs take, each a command of its own.
    fn events(self) -> &'static [&'static str] {
        match self {
            Agent::Claude => &[
                "SessionStart",
                "UserPromptSubmit",
                "PreToolUse",
                "PostToolUse",
                "PostToolUseFailure",
                "PermissionRequest",
                "Notification",
                "Stop",
                "StopFailure",
                "SessionEnd",
            ],
            Agent::Codex => &[
                "SessionStart",
                "UserPromptSubmit",
                "PreToolUse",
                "PostToolUse",
                "PermissionRequest",
                "Stop",
                "SessionEnd",
                "Interrupt",
            ],
            // Hermes reports through the events its plugin registers.
            Agent::Hermes => &[],
        }
    }

    /// Its config folder, whose presence says it is installed, and the file its hooks go in.
    pub fn config(self) -> anyhow::Result<(PathBuf, PathBuf)> {
        let home = dirs::home_dir().context("agents: the platform names no home folder")?;
        let (folder, file) = match self {
            Agent::Claude => {
                let folder = env::var_os("CLAUDE_CONFIG_DIR")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| home.join(".claude"));
                let file = folder.join("settings.json");
                (folder, file)
            }
            Agent::Codex => {
                let folder = env::var_os("CODEX_HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| home.join(".codex"));
                let file = folder.join("hooks.json");
                (folder, file)
            }
            Agent::Hermes => {
                let folder = hermes::home()?;
                let file = hermes::folder(&folder).join("__init__.py");
                (folder, file)
            }
        };
        Ok((folder, file))
    }
}

/// Which agents this machine has, which of them already report, and what could not be read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub present: Vec<Agent>,
    pub installed: Vec<Agent>,
    pub failed: Vec<String>,
}

impl State {
    /// Whether every agent found already reports.
    pub fn reports(&self) -> bool {
        !self.present.is_empty() && self.installed.len() == self.present.len()
    }
}

/// The agents this machine has, and those of them whose hooks name this program.
pub fn state() -> State {
    let exe = match env::current_exe() {
        Ok(exe) => exe,
        Err(error) => {
            log::error!("agents: the program has no path: {error}");
            return State::default();
        }
    };
    let mut state = State::default();
    for agent in Agent::ALL {
        let (folder, file) = match agent.config() {
            Ok(found) => found,
            Err(error) => {
                state.failed.push(format!("{error:#}"));
                continue;
            }
        };
        match fs::metadata(&folder) {
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => continue,
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => {
                state
                    .failed
                    .push(format!("agents: cannot read {}: {error}", folder.display()));
                continue;
            }
        }
        seen(&mut state, &exe, agent, &file);
    }
    state
}

/// Which of `files`' agents already report; a file that cannot be read is named and counts for none.
pub fn survey(exe: &Path, files: &[(Agent, PathBuf)]) -> State {
    let mut state = State::default();
    for (agent, file) in files {
        seen(&mut state, exe, *agent, file);
    }
    state
}

/// Notes one present agent and whether it already reports.
fn seen(state: &mut State, exe: &Path, agent: Agent, file: &Path) {
    state.present.push(agent);
    match installed(exe, file, agent) {
        Ok(true) => state.installed.push(agent),
        Ok(false) => {}
        Err(error) => {
            log::warn!("agents: {error:#}");
            state.failed.push(format!("{error:#}"));
        }
    }
}

/// Whether `file` names this program's report of `agent` under every event it writes.
fn installed(exe: &Path, file: &Path, agent: Agent) -> anyhow::Result<bool> {
    if agent == Agent::Hermes {
        return hermes::current(exe, &hermes::home()?);
    }
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(error) => {
            return Err(error).with_context(|| format!("agents: cannot read {}", file.display()));
        }
    };
    let root: Value = serde_json::from_str(&text)
        .with_context(|| format!("agents: {} is no JSON", file.display()))?;
    let found = root
        .get("hooks")
        .and_then(Value::as_object)
        .is_some_and(|hooks| {
            agent.events().iter().all(|event| {
                hooks
                    .get(*event)
                    .and_then(Value::as_array)
                    .is_some_and(|groups| {
                        groups.iter().any(|group| {
                            group
                                .get("hooks")
                                .and_then(Value::as_array)
                                .is_some_and(|list| {
                                    list.iter().any(|hook| reports(hook, agent.name(), event))
                                })
                        })
                    })
            })
        });
    Ok(found)
}

/// Adds the agents' hooks to their configs, or takes them out, and logs what it did.
pub fn apply(exe: &Path, state: &State, add: bool) -> Vec<(Agent, anyhow::Result<()>)> {
    let agents = if add {
        state.present.clone()
    } else {
        state.installed.clone()
    };
    agents
        .into_iter()
        .map(|agent| {
            let done = edit(exe, agent, add);
            match &done {
                Ok(file) => log::info!(
                    "agents: {}'s hooks {} {}",
                    agent.name(),
                    if add { "installed in" } else { "removed from" },
                    file.display()
                ),
                Err(error) => log::error!("agents: {}: {error:#}", agent.name()),
            }
            (agent, done.map(|_| ()))
        })
        .collect()
}

/// Adds `agent`'s hooks to its config, or takes them out; the file or folder it wrote.
pub fn edit(exe: &Path, agent: Agent, add: bool) -> anyhow::Result<PathBuf> {
    if agent == Agent::Hermes {
        let home = hermes::home()?;
        hermes::edit(exe, add, &home)?;
        return Ok(hermes::folder(&home));
    }
    let (_, file) = agent.config()?;
    let root = read(&file)?;
    let root = merged(root, exe, agent, add)?;
    write(&file, &root)?;
    Ok(file)
}

/// `root` with `agent`'s hooks added, after any of this program's went out.
fn merged(mut root: Value, exe: &Path, agent: Agent, add: bool) -> anyhow::Result<Value> {
    let object = root
        .as_object_mut()
        .context("agents: the settings are no JSON object")?;
    let hooks = object.entry("hooks").or_insert_with(|| json!({}));
    let hooks = hooks
        .as_object_mut()
        .context("agents: their \"hooks\" is no JSON object")?;
    // Ours goes out of every event, including ones another release wrote.
    for (event, list) in hooks.iter_mut() {
        let list = list
            .as_array_mut()
            .with_context(|| format!("agents: their {event} is no list"))?;
        for group in list.iter_mut() {
            strip(group, agent.name());
        }
        list.retain(|group| {
            !group
                .get("hooks")
                .and_then(Value::as_array)
                .is_some_and(Vec::is_empty)
        });
    }
    if add {
        for event in agent.events() {
            let command = command(exe, agent.name(), event)?;
            let list = hooks.entry(*event).or_insert_with(|| json!([]));
            let list = list
                .as_array_mut()
                .with_context(|| format!("agents: their {event} is no list"))?;
            list.push(json!({
                "hooks": [{"type": "command", "command": command, "timeout": timeout(agent, event)}]
            }));
        }
    }
    hooks.retain(|_, list| !list.as_array().is_some_and(Vec::is_empty));
    Ok(root)
}

/// How long a report may take, three where Codex clamps and five elsewhere.
fn timeout(agent: Agent, event: &str) -> u32 {
    match (agent, event) {
        (Agent::Codex, "SessionEnd" | "Interrupt") => 3,
        _ => 5,
    }
}

/// Takes this program's hooks for `agent` out of one group.
fn strip(group: &mut Value, agent: &str) {
    let Some(list) = group.get_mut("hooks").and_then(Value::as_array_mut) else {
        return;
    };
    list.retain(|hook| !names(hook, agent));
}

/// Whether one hook is this program's report of `agent`.
fn names(hook: &Value, agent: &str) -> bool {
    let Some(command) = hook.get("command").and_then(Value::as_str) else {
        return false;
    };
    let words = words(command);
    words.len() >= 3 && names_program(&words[0]) && words[1] == "hook" && words[2] == agent
}

/// Whether one hook is this program's report of `agent` under `event`.
fn reports(hook: &Value, agent: &str, event: &str) -> bool {
    let Some(command) = hook.get("command").and_then(Value::as_str) else {
        return false;
    };
    let words = words(command);
    words.len() >= 4
        && names_program(&words[0])
        && words[1] == "hook"
        && words[2] == agent
        && words[3] == event
}

/// Whether `word` names this program, under the name this copy has or the one it had before.
fn names_program(word: &str) -> bool {
    let name = Path::new(word).file_name();
    name == Some(OsStr::new(PROGRAM)) || name == Some(OsStr::new(OLD_PROGRAM))
}

/// The command that reports one `event` of `agent`.
fn command(exe: &Path, agent: &str, event: &str) -> anyhow::Result<String> {
    Ok(format!("{} hook {agent} {event}", quoted(exe)?))
}

/// `exe` as one shell word: bare when a shell reads it whole, single-quoted otherwise.
fn quoted(exe: &Path) -> anyhow::Result<String> {
    let path = exe
        .to_str()
        .context("agents: the program's path is not UTF-8")?;
    let plain = path
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "/._+-".contains(c));
    Ok(if plain {
        path.to_owned()
    } else {
        format!("'{}'", path.replace('\'', r"'\''"))
    })
}

/// A shell command's words, its quotes and backslashes read as a shell reads them.
fn words(command: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quote = None;
    let mut chars = command.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(open), c) if c == open => quote = None,
            (Some(_), c) => word.push(c),
            (None, '\\') => {
                if let Some(c) = chars.next() {
                    word.push(c);
                }
            }
            (None, c @ ('\'' | '"')) => quote = Some(c),
            (None, c) if c.is_whitespace() => {
                if !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
            }
            (None, c) => word.push(c),
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// The settings file's JSON, empty when it holds none yet.
fn read(file: &Path) -> anyhow::Result<Value> {
    match fs::read_to_string(file) {
        Ok(text) => serde_json::from_str(&text)
            .with_context(|| format!("agents: {} is no JSON", file.display())),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(json!({})),
        Err(error) => Err(error).with_context(|| format!("agents: cannot read {}", file.display())),
    }
}

/// Writes `root` to `file` whole, so a reader sees the old file or the new.
fn write(file: &Path, root: &Value) -> anyhow::Result<()> {
    let file = target(file)?;
    // A config the user keeps private stays private, and a new one is theirs alone.
    let mode = fs::metadata(&file)
        .map(|meta| meta.permissions().mode() & 0o777)
        .unwrap_or(0o600);
    let text = serde_json::to_string_pretty(root)? + "\n";
    let (temp, mut temp_file) = pour(&file, mode)?;
    let wrote = temp_file.write_all(text.as_bytes());
    drop(temp_file);
    if let Err(error) = wrote {
        let _ = fs::remove_file(&temp);
        return Err(error).with_context(|| format!("agents: cannot write {}", temp.display()));
    }
    fs::rename(&temp, &file).with_context(|| format!("agents: cannot replace {}", file.display()))
}

/// A new file beside `base` of a name none can guess, at `mode`, never an existing entry.
pub(crate) fn pour(base: &Path, mode: u32) -> anyhow::Result<(PathBuf, fs::File)> {
    pour_with(base, mode, |count| {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|age| age.subsec_nanos())
            .unwrap_or(0);
        format!("{}.{nanos}.{count}", std::process::id())
    })
}

/// `pour` with the name's own part from `tag`, which a test fixes to take one.
fn pour_with(
    base: &Path,
    mode: u32,
    tag: impl Fn(u64) -> String,
) -> anyhow::Result<(PathBuf, fs::File)> {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let name = base
        .file_name()
        .context("agents: the settings file has no name")?
        .to_string_lossy()
        .into_owned();
    for _ in 0..8 {
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let temp = base.with_file_name(format!(".{name}.{}.tmp", tag(count)));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(&temp)
        {
            Ok(file) => {
                // The umask may have stripped bits: the file gets the mode asked for.
                if let Err(error) = file.set_permissions(fs::Permissions::from_mode(mode)) {
                    let _ = fs::remove_file(&temp);
                    return Err(error)
                        .with_context(|| format!("agents: cannot set {}'s mode", temp.display()));
                }
                return Ok((temp, file));
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => {
                return Err(error)
                    .with_context(|| format!("agents: cannot write {}", temp.display()));
            }
        }
    }
    bail!("agents: no temp file beside {}", base.display())
}

/// The file itself, or the file a symlink names, so a dotfile link stays a link.
fn target(file: &Path) -> anyhow::Result<PathBuf> {
    match fs::symlink_metadata(file) {
        Ok(meta) if meta.file_type().is_symlink() => fs::canonicalize(file)
            .with_context(|| format!("agents: cannot resolve {}", file.display())),
        _ => Ok(file.to_path_buf()),
    }
}
