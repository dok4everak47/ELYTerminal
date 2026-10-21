use std::path::Path;
use std::path::PathBuf;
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
];

impl Agent {
    /// The agent `name` calls itself: a hook's app, or a program's name.
    pub fn named(name: &str) -> Option<Agent> {
        NAMES
            .iter()
            .find(|(each, _)| each.eq_ignore_ascii_case(name))
            .map(|(_, agent)| *agent)
    }
}

/// A path's file name, without its folders.
fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The agent `exe` and `args` name, if either does: a wrapper script or the node running it stands where the tool's own name would, so the first two arguments are read too.
pub fn of(exe: Option<&Path>, args: &[String]) -> Option<Agent> {
    let named = |path: &str| {
        let file = file_name(path);
        NAMES
            .iter()
            .find(|(name, _)| file.eq_ignore_ascii_case(name))
            .map(|(_, agent)| *agent)
    };
    exe.and_then(|exe| named(&exe.to_string_lossy()))
        .or_else(|| args.first().and_then(|arg| named(arg)))
        .or_else(|| args.get(1).and_then(|arg| named(arg)))
}

/// Whether the group that reported has left: only that clears its app, never a group first seen.
fn left(report: Option<i32>, group: Option<i32>) -> bool {
    report.is_some_and(|report| Some(report) != group)
}

/// Follows the agent leading the session's foreground, and tells the view of each change.
pub fn follow(cx: &mut Context<TerminalView>) -> Task<()> {
    cx.spawn(async move |view, cx| {
        let mut seen: Option<Option<(i32, Option<PathBuf>)>> = None;
        let mut agent: Option<Agent> = None;
        let mut unread = false;
        loop {
            cx.background_executor().timer(CHECK).await;
            let Ok((pid, lead)) = view.update(cx, |view, _| (view.pty.pid, leader(&view.pty)))
            else {
                break;
            };
            let program = match lead {
                Ok(lead) => {
                    unread = false;
                    cx.background_executor()
                        .spawn(async move { running(lead) })
                        .await
                        .ok()
                }
                Err(error) => {
                    if !unread {
                        log::debug!("terminal {pid}: its foreground does not read: {error}");
                        unread = true;
                    }
                    None
                }
            };
            if seen.as_ref() == Some(&program) {
                continue;
            }
            seen = Some(program.clone());
            let group = program.as_ref().map(|(group, _)| *group);
            let found = match program {
                Some((group, exe)) => {
                    cx.background_executor()
                        .spawn(async move {
                            // Arguments that do not read leave the executable's own name to answer.
                            let args = match launch(group) {
                                Ok((args, _)) => args,
                                Err(error) => {
                                    log::debug!(
                                        "terminal {pid}: its arguments do not read: {error}"
                                    );
                                    Vec::new()
                                }
                            };
                            of(exe.as_deref(), &args)
                        })
                        .await
                }
                None => None,
            };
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
                    let left = left(view.report_group, group);
                    view.foreground_group = group;
                    if left {
                        view.report_group = None;
                        view.report_app = None;
                        log::info!("terminal {pid}: its report's agent left the foreground");
                    }
                    if found_changed {
                        view.agent = found;
                    }
                    if found_changed || left {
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

#[cfg(test)]
mod tests;
