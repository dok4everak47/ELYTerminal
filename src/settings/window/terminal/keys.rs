//! The commands the settings list, and the keys the keymap gives each.

use ely_gpui_component::{
    forms::{Copy, Paste, SelectAll},
    settings::Shortcut,
};
use gpui::{Action, App, KeyContext};

use super::OpenSettings;
use crate::{
    launcher::OpenFolder,
    menus::{Bigger, Minimize, Quit, ResetSize, Smaller},
    palette::TogglePalette,
    term::input::{self, Find, NextPrompt, PreviousPrompt},
    workspace::{
        self, CloseSession, LastSession, NewSession, NextSession, NextWaiting, NextWorktree,
        PreviousSession, PreviousWorktree, SelectSession, SelectWorktree, ToggleMission,
        TogglePanel, ToggleQuick, ToggleSessions,
    },
    worktree::NewWorktree,
};

/// The listed commands, in order: group, name and action.
pub(crate) fn listed() -> Vec<(&'static str, &'static str, Box<dyn Action>)> {
    let mut listed = vec![
        ("Sessions", "New session", NewSession.boxed_clone()),
        ("Sessions", "Open a folder…", OpenFolder.boxed_clone()),
        ("Sessions", "New work tree…", NewWorktree.boxed_clone()),
        (
            "Sessions",
            "Next waiting session",
            NextWaiting.boxed_clone(),
        ),
        ("Sessions", "Close session", CloseSession.boxed_clone()),
        ("Sessions", "Next session", NextSession.boxed_clone()),
        (
            "Sessions",
            "Previous session",
            PreviousSession.boxed_clone(),
        ),
    ];
    let places = PLACES.iter().enumerate();
    listed.extend(places.map(|(ix, name)| ("Sessions", *name, SelectSession(ix).boxed_clone())));
    listed.extend([
        ("Sessions", "Last session", LastSession.boxed_clone()),
        ("Sessions", "Next work tree", NextWorktree.boxed_clone()),
        (
            "Sessions",
            "Previous work tree",
            PreviousWorktree.boxed_clone(),
        ),
    ]);
    listed.extend(
        WORKTREES
            .iter()
            .enumerate()
            .map(|(ix, name)| ("Sessions", *name, SelectWorktree(ix).boxed_clone())),
    );
    listed.extend([
        ("Edit", "Copy", Copy.boxed_clone()),
        ("Edit", "Paste", Paste.boxed_clone()),
        ("Edit", "Select all", SelectAll.boxed_clone()),
        ("Edit", "Find", Find.boxed_clone()),
        ("View", "Previous prompt", PreviousPrompt.boxed_clone()),
        ("View", "Next prompt", NextPrompt.boxed_clone()),
        ("View", "Command palette", TogglePalette.boxed_clone()),
        ("View", "Mission Control", ToggleMission.boxed_clone()),
        ("View", "Quick terminal", ToggleQuick.boxed_clone()),
        ("View", "Toggle sessions", ToggleSessions.boxed_clone()),
        ("View", "Toggle right panel", TogglePanel.boxed_clone()),
        ("View", "Bigger", Bigger.boxed_clone()),
        ("View", "Smaller", Smaller.boxed_clone()),
        ("View", "Reset size", ResetSize.boxed_clone()),
        ("App", "Settings", OpenSettings.boxed_clone()),
        ("App", "Minimize", Minimize.boxed_clone()),
        ("App", "Quit", Quit.boxed_clone()),
    ]);
    listed
}

/// Each listed command's keys in the main window's terminal, a line per binding, from the keymap.
pub(super) fn shortcuts(cx: &App) -> Vec<Shortcut> {
    let stack = [workspace::CONTEXT, input::CONTEXT]
        .map(|name| KeyContext::parse(name).expect("a context name parses"));
    let keymap = cx.key_bindings();
    let keymap = keymap.borrow();
    let mut shortcuts = Vec::new();
    for (group, name, action) in listed() {
        for binding in keymap.bindings_for_action(action.as_ref()) {
            // gpui matches a binding at any depth of the context stack.
            let applies = binding.predicate().is_none_or(|predicate| {
                (1..=stack.len()).any(|depth| predicate.eval(&stack[..depth]))
            });
            if applies {
                let strokes: Vec<String> = binding
                    .keystrokes()
                    .iter()
                    .map(|key| key.unparse())
                    .collect();
                shortcuts.push(Shortcut {
                    group: group.into(),
                    name: name.into(),
                    keys: strokes.join(" ").into(),
                });
            }
        }
    }
    shortcuts
}

/// The names of the work trees Cmd-Alt and the digits show.
const WORKTREES: [&str; 9] = [
    "Work tree 1",
    "Work tree 2",
    "Work tree 3",
    "Work tree 4",
    "Work tree 5",
    "Work tree 6",
    "Work tree 7",
    "Work tree 8",
    "Work tree 9",
];

/// The names of the sessions a digit shows.
const PLACES: [&str; 8] = [
    "Session 1",
    "Session 2",
    "Session 3",
    "Session 4",
    "Session 5",
    "Session 6",
    "Session 7",
    "Session 8",
];
