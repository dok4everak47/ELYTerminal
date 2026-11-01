//! What the view tells a program about the window it stands in: focus, by mode 1004, and visibility, by mode 2033.

use alacritty_terminal::term::TermMode;
use gpui::{Context, Window};

use super::TerminalView;
use crate::term::tap;

impl TerminalView {
    /// Tells a program that asked, by mode 1004, when the terminal gains or loses focus, and one that asked by mode 2033 when the view stops standing visible.
    pub(super) fn refocus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.active = window.is_window_active();
        // The paste question takes the keys to answer it, not the focus the program hears of.
        let focused =
            (self.focus.is_focused(window) || self.paste.is_some()) && window.is_window_active();
        if focused != self.focused {
            self.focused = focused;
            let asked = self.pty.term.lock().mode().contains(TermMode::FOCUS_IN_OUT);
            log::debug!(
                "terminal {}: focus {}{}",
                self.pty.pid,
                if focused { "in" } else { "out" },
                if asked { ", reported" } else { "" }
            );
            if asked {
                self.pty.write(if focused {
                    &b"\x1b[I"[..]
                } else {
                    &b"\x1b[O"[..]
                });
            }
        }
        self.announce();
        cx.notify();
    }

    /// Whether a program that set mode 2033 would hear the view stands visible: the session shown, in an active window.
    pub(super) fn visible(&self) -> bool {
        self.front && self.active
    }

    /// Follows the modes a program set: one that turns 2033 on hears the state it is in from then on, and each change of it.
    pub(super) fn modes_changed(&mut self, flags: tap::Flags, cx: &mut Context<Self>) {
        if flags.visibility && !self.modes.visibility {
            self.reported = self.visible();
        }
        self.modes = flags;
        self.announce();
        cx.notify();
    }

    /// Tells a program that set 2033 that the view's visibility changed.
    pub(super) fn announce(&mut self) {
        let shown = self.visible();
        if !self.modes.visibility || shown == self.reported {
            return;
        }
        self.reported = shown;
        log::info!(
            "terminal {}: {}",
            self.pty.pid,
            if shown {
                "stands visible"
            } else {
                "stands hidden"
            }
        );
        self.pty.write(tap::visibility(shown));
    }
}
