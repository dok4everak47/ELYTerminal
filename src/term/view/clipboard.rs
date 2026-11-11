//! The clipboard write a program asks for through OSC 52, and the question it answers.

use ely_gpui_component::overlays::ConfirmDialog;
use gpui::{App, Context, SharedString, Window};

use super::TerminalView;
use crate::settings::{ClipboardWrite, SettingsStore};

/// A program's clipboard write waiting on its question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Asked {
    pub(crate) text: String,
    /// Whether it asked for the selection this system keeps rather than the clipboard.
    pub(crate) selection: bool,
}

impl TerminalView {
    /// Takes a program's OSC 52 write: copied at once, or asked about when the setting says so.
    pub(crate) fn store(
        &mut self,
        kind: alacritty_terminal::term::ClipboardType,
        text: String,
        cx: &mut Context<Self>,
    ) {
        let selection = kind == alacritty_terminal::term::ClipboardType::Selection;
        match SettingsStore::get(cx).clipboard_write {
            ClipboardWrite::Allow => {
                log::info!("terminal {}: OSC 52 writes the {kind:?}", self.pty.pid);
                self.copy_text(text, selection, cx);
            }
            ClipboardWrite::Ask => self.ask_store(text, selection, cx),
        }
    }

    /// Holds a program's write when the setting asks for a question, and copies it at once otherwise.
    pub(crate) fn ask_store(&mut self, text: String, selection: bool, cx: &mut Context<Self>) {
        if self.clipboard.is_some() {
            log::info!(
                "terminal {}: a clipboard write arrived over one already asked, and is dropped",
                self.pty.pid
            );
            return;
        }
        log::info!(
            "terminal {}: asks before a program writes {} bytes to the clipboard",
            self.pty.pid,
            text.len()
        );
        self.clipboard = Some(Asked { text, selection });
        cx.notify();
    }

    /// The question a program's clipboard write answers, shown while one is asked.
    pub(super) fn store_dialog(&self, cx: &Context<Self>) -> Option<ConfirmDialog> {
        let asked = self.clipboard.as_ref()?;
        let body: SharedString = format!(
            "{}\n\n{}",
            if asked.selection {
                "A program wants to replace the selection."
            } else {
                "A program wants to replace the clipboard."
            },
            preview(&asked.text, 3)
        )
        .into();
        let view = cx.entity();
        let closing = view.clone();
        let dialog = ConfirmDialog::new(
            "clipboard-write",
            "Replace the clipboard?",
            body,
            move |_, cx| {
                closing.update(cx, |view, cx| {
                    view.clipboard = None;
                    cx.notify();
                });
            },
        );
        let asked = asked.clone();
        let confirmed = move |_: &mut Window, cx: &mut App| {
            view.update(cx, |view, cx| {
                view.clipboard = None;
                log::info!("terminal {}: the clipboard write is allowed", view.pty.pid);
                view.copy_text(asked.text.clone(), asked.selection, cx);
            });
        };
        Some(dialog.confirm("Copy").destructive().on_confirm(confirmed))
    }
}

/// The first `most` lines of `text`, each cut at 120 characters, with a count of what is left out.
pub(crate) fn preview(text: &str, most: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let shown = lines.len().min(most).max(1);
    let mut out: Vec<String> = lines
        .iter()
        .take(shown)
        .map(|line| {
            let cut: String = line.chars().take(120).collect();
            if cut.chars().count() < line.chars().count() {
                format!("{cut}…")
            } else {
                cut
            }
        })
        .collect();
    if out.is_empty() {
        out.push(String::new());
    }
    if lines.len() > shown {
        out.push(format!("… and {} more lines", lines.len() - shown));
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::preview;

    #[test]
    fn a_short_text_shows_whole() {
        assert_eq!(preview("hello", 3), "hello");
    }

    #[test]
    fn past_the_lines_it_shows_the_count_stays() {
        assert_eq!(preview("a\nb\nc\nd\ne", 3), "a\nb\nc\n… and 2 more lines");
    }

    #[test]
    fn a_long_line_is_cut() {
        let long = "x".repeat(200);
        let shown = preview(&long, 3);
        assert_eq!(shown.chars().count(), 121, "120 characters and an ellipsis");
        assert!(shown.ends_with('…'));
    }

    #[test]
    fn an_empty_write_shows_one_empty_line() {
        assert_eq!(preview("", 3), "");
    }
}
