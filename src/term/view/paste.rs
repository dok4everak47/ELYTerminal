//! The paste a program did not agree to frame, asked before a line ending goes out as Enter.

use alacritty_terminal::term::TermMode;
use ely_gpui_component::overlays::ConfirmDialog;
use gpui::{App, Context, SharedString, Window};

use super::TerminalView;

/// A paste waiting on its question: the text, and how many line endings it holds.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Asked {
    text: String,
    lines: usize,
}

/// How many line endings `text` holds, each one what Enter sends; `\r\n` counts once, as a line ends once.
fn endings(text: &str) -> usize {
    let mut count = 0;
    let mut previous = '\0';
    for ch in text.chars() {
        if matches!(ch, '\r' | '\n') && !(ch == '\n' && previous == '\r') {
            count += 1;
        }
        previous = ch;
    }
    count
}

impl TerminalView {
    /// Pastes `text`, or asks first when the program would read its line endings as commands.
    pub(crate) fn ask_paste(&mut self, text: &str, cx: &mut Context<Self>) {
        // One question at a time: a second paste is dropped whether or not it would have needed one.
        if self.paste.is_some() {
            log::debug!(
                "terminal {}: a paste asked over one already asked",
                self.pty.pid
            );
            return;
        }
        let bracketed = self
            .pty
            .term
            .lock()
            .mode()
            .contains(TermMode::BRACKETED_PASTE);
        // A bracketed paste loses ESC and Ctrl-C, so its frame cannot end early: it needs no question.
        let lines = endings(text);
        if bracketed || lines == 0 {
            self.paste_text(text, cx);
            return;
        }
        log::info!(
            "terminal {}: asks before pasting {lines} line endings",
            self.pty.pid
        );
        self.paste = Some(Asked {
            text: text.to_owned(),
            lines,
        });
        cx.notify();
    }

    /// The question before a paste the program did not agree to frame, shown while one is asked.
    pub(super) fn paste_dialog(&self, cx: &Context<Self>) -> Option<ConfirmDialog> {
        let asked = self.paste.as_ref()?;
        let title: SharedString = match asked.lines {
            1 => "Paste a line?".into(),
            lines => format!("Paste {lines} lines?").into(),
        };
        let view = cx.entity();
        let closing = view.clone();
        let dialog = ConfirmDialog::new(
            "paste-confirm",
            title,
            "Each line runs as a command.",
            move |_, cx| {
                closing.update(cx, |view, cx| {
                    view.paste = None;
                    cx.notify();
                });
            },
        );
        let text = asked.text.clone();
        let confirmed = move |_: &mut Window, cx: &mut App| {
            view.update(cx, |view, cx| view.paste_text(&text, cx));
        };
        Some(dialog.confirm("Paste").destructive().on_confirm(confirmed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_carriage_return_ends_a_line_as_the_enter_key_does() {
        assert_eq!(endings("one line"), 0);
        assert_eq!(endings("a\nb"), 1);
        assert_eq!(endings("a\rb"), 1, "a bare carriage return runs as Enter");
        assert_eq!(endings("a\r\nb"), 1, "one ending, not two");
        assert_eq!(endings("a\nb\rc\r\nd"), 3);
        assert_eq!(endings("\n"), 1);
        // A tab and a control character run nothing by themselves.
        assert_eq!(endings("a\tb\x07c"), 0);
    }
}
