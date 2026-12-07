//! The main window's keys.

use gpui::{App, KeyBinding};

use super::{
    CONTEXT, CloseMission, CloseSession, LastSession, NewSession, NextSession, NextWaiting,
    NextWorktree, PreviousSession, PreviousWorktree, SelectSession, SelectWorktree, ToggleMission,
    TogglePanel, ToggleQuick, ToggleSessions,
};
use crate::quick::KEY;
use crate::{launcher::OpenFolder, worktree::NewWorktree};

/// Ghostty's keys: Cmd on macOS; off it, Ctrl-Shift for keys a terminal takes, Alt for digits.
pub fn bind_keys(cx: &mut App) {
    let (sessions, panel, new, open, close, digit) = if cfg!(target_os = "macos") {
        ("cmd-b", "cmd-alt-b", "cmd-t", "cmd-o", "cmd-w", "cmd")
    } else {
        (
            "ctrl-shift-b",
            "ctrl-shift-alt-b",
            "ctrl-shift-t",
            "ctrl-shift-o",
            "ctrl-shift-w",
            "alt",
        )
    };
    let mission = if cfg!(target_os = "macos") {
        "cmd-shift-m"
    } else {
        "ctrl-shift-m"
    };
    let quick = if cfg!(target_os = "macos") {
        KEY.0
    } else {
        KEY.1
    };
    // A work tree's keys: Cmd-Alt on macOS, where Cmd-N names a session; Ctrl-Alt off it, where Alt-N does.
    let (tree_previous, tree_next, tree_digit) = if cfg!(target_os = "macos") {
        ("cmd-alt-[", "cmd-alt-]", "cmd-alt")
    } else {
        ("ctrl-alt-[", "ctrl-alt-]", "ctrl-alt")
    };
    let waiting = if cfg!(target_os = "macos") {
        "cmd-shift-u"
    } else {
        "ctrl-shift-u"
    };
    let worktree = if cfg!(target_os = "macos") {
        "cmd-shift-n"
    } else {
        "ctrl-shift-n"
    };
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new(sessions, ToggleSessions, context),
        KeyBinding::new(panel, TogglePanel, context),
        KeyBinding::new(new, NewSession, context),
        KeyBinding::new(open, OpenFolder, context),
        KeyBinding::new(worktree, NewWorktree, context),
        KeyBinding::new(waiting, NextWaiting, context),
        KeyBinding::new(close, CloseSession, context),
        KeyBinding::new("ctrl-tab", NextSession, context),
        KeyBinding::new("ctrl-shift-tab", PreviousSession, context),
        KeyBinding::new(mission, ToggleMission, context),
        KeyBinding::new("escape", CloseMission, Some("Mission")),
        KeyBinding::new(quick, ToggleQuick, context),
        KeyBinding::new(&format!("{digit}-9"), LastSession, context),
        KeyBinding::new(tree_previous, PreviousWorktree, context),
        KeyBinding::new(tree_next, NextWorktree, context),
    ]);
    cx.bind_keys(
        (1..=8).map(|n| KeyBinding::new(&format!("{digit}-{n}"), SelectSession(n - 1), context)),
    );
    cx.bind_keys(
        (1..=9)
            .map(|n| KeyBinding::new(&format!("{tree_digit}-{n}"), SelectWorktree(n - 1), context)),
    );
}

#[cfg(test)]
mod tests {
    use gpui::Keystroke;

    #[test]
    fn a_work_tree_s_keys_parse_with_their_modifiers() {
        let previous = Keystroke::parse("cmd-alt-[").expect("the previous work tree's key");
        assert_eq!(previous.key, "[");
        assert!(previous.modifiers.alt && previous.modifiers.platform);
        let named = Keystroke::parse("cmd-alt-9").expect("the ninth work tree's key");
        assert_eq!(named.key, "9");
        assert!(named.modifiers.alt && named.modifiers.platform);
    }
}
