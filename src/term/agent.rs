use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui::{Context, Task};

use super::herdr::unix::{launch, leader, running};
use super::view::{TerminalEvent, TerminalView};

/// How often the session's foreground program is checked.
const CHECK: Duration = Duration::from_millis(500);

/// A coding agent a session may run, as the program leading its foreground names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    Claude,
    Codex,
    Gemini,
    OpenCode,
    Amp,
    Copilot,
    Cursor,
    Droid,
    Goose,
    Aider,
    Crush,
    Qwen,
    Kimi,
    Mistral,
    Kiro,
    Antigravity,
    Hermes,
    Pi,
    Omp,
    Devin,
    Kilo,
    Qoder,
    Letta,
    Mastra,
    Grok,
    DeepSeek,
}

impl Agent {
    /// How a row names it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::Codex => "Codex",
            Self::Gemini => "Gemini",
            Self::OpenCode => "OpenCode",
            Self::Amp => "Amp",
            Self::Copilot => "Copilot",
            Self::Cursor => "Cursor",
            Self::Droid => "Droid",
            Self::Goose => "Goose",
            Self::Aider => "Aider",
            Self::Crush => "Crush",
            Self::Qwen => "Qwen",
            Self::Kimi => "Kimi",
            Self::Mistral => "Mistral",
            Self::Kiro => "Kiro",
            Self::Antigravity => "Antigravity",
            Self::Hermes => "Hermes",
            Self::Pi => "Pi",
            Self::Omp => "Omp",
            Self::Devin => "Devin",
            Self::Kilo => "Kilo",
            Self::Qoder => "Qoder",
            Self::Letta => "Letta",
            Self::Mastra => "Mastra",
            Self::Grok => "Grok",
            Self::DeepSeek => "DeepSeek",
        }
    }
}

/// The program name that means each agent.
const NAMES: &[(&str, Agent)] = &[
    ("claude", Agent::Claude),
    ("codex", Agent::Codex),
    ("gemini", Agent::Gemini),
    ("opencode", Agent::OpenCode),
    ("amp", Agent::Amp),
    ("copilot", Agent::Copilot),
    ("cursor-agent", Agent::Cursor),
    ("droid", Agent::Droid),
    ("goose", Agent::Goose),
    ("aider", Agent::Aider),
    ("crush", Agent::Crush),
    ("qwen", Agent::Qwen),
    ("kimi", Agent::Kimi),
    ("mistral", Agent::Mistral),
    ("kiro", Agent::Kiro),
    ("antigravity", Agent::Antigravity),
    ("hermes", Agent::Hermes),
    ("dsh", Agent::DeepSeek),
    ("dsh-tui", Agent::DeepSeek),
    ("dst", Agent::DeepSeek),
];

/// The names herdr reports its agents under, where they are no program's own name.
const HERDR_NAMES: &[(&str, Agent)] = &[
    ("pi", Agent::Pi),
    ("omp", Agent::Omp),
    ("devin", Agent::Devin),
    ("kilo", Agent::Kilo),
    ("qodercli", Agent::Qoder),
    ("letta", Agent::Letta),
    ("cursor", Agent::Cursor),
    ("mastracode", Agent::Mastra),
    ("antigravity-cli", Agent::Antigravity),
    ("grok", Agent::Grok),
];

impl Agent {
    /// The agent `name` calls itself: a hook's app, herdr's id, or a program's name.
    pub fn named(name: &str) -> Option<Agent> {
        named(NAMES, name).or_else(|| named(HERDR_NAMES, name))
    }
}

/// A path's file name, without its folders.
fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The agent `name` is in `list`, matched whole and without its case.
fn named(list: &[(&str, Agent)], name: &str) -> Option<Agent> {
    list.iter()
        .find(|(each, _)| name.eq_ignore_ascii_case(each))
        .map(|(_, agent)| *agent)
}

/// The path a launcher's script ends with, where the script's own name hides the agent: `dsh` execs node on a `bin.js`, so only the package or the checkout around it names it.
const SCRIPTS: &[(&str, Agent)] = &[
    ("@deepseek-ai/dsh/lib/bin.js", Agent::DeepSeek),
    ("deepseek-harness/apps/cli/lib/bin.js", Agent::DeepSeek),
    ("@deepseek-harness-tui/dsh-tui/bin/dsh-tui.js", Agent::DeepSeek),
];

/// The agent a program's path names: its file's own name, else a launcher's script it runs.
fn path_named(path: &str) -> Option<Agent> {
    named(NAMES, file_name(path)).or_else(|| {
        SCRIPTS
            .iter()
            .find(|(script, _)| path.ends_with(script))
            .map(|(_, agent)| *agent)
    })
}

/// The agent `exe` and `args` name, if either does: a wrapper script or the node running it stands where the tool's own name would, so the first two arguments are read too.
pub fn of(exe: Option<&Path>, args: &[String]) -> Option<Agent> {
    exe.and_then(|exe| path_named(&exe.to_string_lossy()))
        .or_else(|| args.first().and_then(|arg| path_named(arg)))
        .or_else(|| args.get(1).and_then(|arg| path_named(arg)))
}

/// `dst` (`dsh-tui`) keeps its own node process as the foreground leader and runs the chosen backend as a child, so the foreground detector only ever sees DeepSeek. It writes the active backend to this file, which `dsh-tui.js` says the row reads.
const DSH_LAST_RUN: &str = ".dsh-tui/last-run.json";

/// The path `dst` records its active backend at.
fn last_run_path() -> Option<PathBuf> {
    dirs::home_dir().map(|home| home.join(DSH_LAST_RUN))
}

/// What `dst` recorded as its active backend, and the pid it ran it under: `claude` and `codex` promote to their own agents, anything else stays DeepSeek.
fn parse_last_run(text: &str) -> Option<(Agent, Option<u32>)> {
    #[derive(serde::Deserialize)]
    struct LastRun {
        #[serde(rename = "backendId")]
        backend_id: String,
        #[serde(default)]
        pid: Option<u32>,
    }
    let LastRun { backend_id, pid } = serde_json::from_str(text).ok()?;
    // `dst` must name a backend, or the record names no agent this session runs.
    if backend_id.is_empty() {
        return None;
    }
    let agent = match backend_id.as_str() {
        "claude" => Agent::Claude,
        "codex" => Agent::Codex,
        // `dsh` and `deepseek` stay the harness's own brand; anything else the app does not know.
        "dsh" | "deepseek" => Agent::DeepSeek,
        other => {
            log::debug!("agent: last-run backend {other:?} is no agent this app knows");
            return None;
        }
    };
    Some((agent, pid))
}

/// The agent `dst` runs in the session `pid` leads, read from the file it writes; the backend's pid must hang below `pid`, or the file names none, so another `dst` does not answer for this one.
pub(crate) fn dispatch(session_pid: u32) -> Option<Agent> {
    let path = last_run_path()?;
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => {
            log::error!("agent: {path:?} does not read: {error}");
            return None;
        }
    };
    let (agent, recorded) = parse_last_run(&text)?;
    match recorded {
        Some(recorded) if !super::herdr::unix::is_descendant(recorded as i32, session_pid as i32) => {
            log::debug!("agent: {path:?} names pid {recorded}, not below session {session_pid}");
            None
        }
        _ => Some(agent),
    }
}

/// Whether the group that reported has left: only that clears its app, never a group first seen.
fn left(report: Option<i32>, group: Option<i32>) -> bool {
    report.is_some_and(|report| Some(report) != group)
}

/// Follows the agent leading the session's foreground, and tells the view of each change.
pub fn follow(cx: &mut Context<TerminalView>) -> Task<()> {
    cx.spawn(async move |view, cx| {
        let mut agent: Option<Agent> = None;
        let mut polled = false;
        // Each read keeps its own mark, so one failing read does not silence the other's note.
        let (mut unread, mut unread_args) = (String::new(), String::new());
        loop {
            cx.background_executor().timer(CHECK).await;
            let Ok((pid, lead)) = view.update(cx, |view, _| (view.pty.pid, leader(&view.pty)))
            else {
                break;
            };
            let program = match lead {
                Ok(lead) => {
                    unread.clear();
                    cx.background_executor()
                        .spawn(async move { running(lead) })
                        .await
                        .ok()
                }
                Err(error) => {
                    note(&mut unread, pid, "its foreground does not read", &error);
                    None
                }
            };
            let group = program.as_ref().map(|(group, _)| *group);
            let (found, unreadable) = match program {
                Some((group, exe)) => {
                    cx.background_executor()
                        .spawn(async move {
                            // Arguments that do not read leave the executable's own name to answer.
                            match launch(group) {
                                Ok((args, _)) => {
                                    let mut found = of(exe.as_deref(), &args);
                                    // `dst` runs its backend as a child of its own node, so the foreground reads as DeepSeek; its file names the one it switched to.
                                    if found == Some(Agent::DeepSeek) {
                                        if let Some(dispatched) = dispatch(pid) {
                                            found = Some(dispatched);
                                        }
                                    }
                                    (found, None)
                                }
                                Err(error) => (of(exe.as_deref(), &[]), Some(error)),
                            }
                        })
                        .await
                }
                None => (None, None),
            };
            match unreadable {
                Some(error) => note(&mut unread_args, pid, "its arguments do not read", &error),
                None => unread_args.clear(),
            }
            let found_changed = found != agent;
            if found_changed {
                agent = found;
                match found {
                    Some(agent) => log::info!("terminal {pid}: {} runs here", agent.name()),
                    None => log::debug!("terminal {pid}: its foreground is no agent"),
                }
            }
            if view
                .update(cx, |view, cx| {
                    let first = !polled;
                    polled = true;
                    let left = left(view.report_group, group);
                    if left {
                        view.report_group = None;
                        view.report_app = None;
                        log::info!("terminal {pid}: its report's agent left the foreground");
                    }
                    if found_changed {
                        view.agent = found;
                    }
                    // A report before the first poll names an agent no event has drawn yet.
                    let stamped = left || (first && view.report_group.is_some());
                    if found_changed || stamped {
                        cx.emit(TerminalEvent::Agent(view.agent));
                    }
                })
                .is_err()
            {
                break;
            }
        }
    })
}

/// Logs `what` failed once while it lasts, so a program that stays unreadable is said once.
fn note(failed: &mut String, pid: u32, what: &str, error: &std::io::Error) {
    let text = format!("terminal {pid}: {what}: {error}");
    if *failed != text {
        log::debug!("{text}");
        *failed = text;
    }
}

#[cfg(test)]
mod tests;
