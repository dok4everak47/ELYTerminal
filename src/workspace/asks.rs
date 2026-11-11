//! The question a program's clipboard write asks, put where the session need not be drawn to answer it.

use ely_gpui_component::overlays::ConfirmDialog;
use gpui::{AnyElement, Context, IntoElement, SharedString, Window};

use super::Workspace;
use crate::term::view::clipboard::preview;

impl Workspace {
    /// The question one of the sessions' programs asked, if one waits: the first that does.
    pub(super) fn clipboard_ask(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let (index, session) = self
            .sessions
            .iter()
            .enumerate()
            .find(|(_, session)| session.terminal.read(cx).clipboard_ask().is_some())?;
        let terminal = session.terminal.clone();
        let asked = terminal.read(cx).clipboard_ask()?.clone();
        let name = self.sessions[index].display_title(cx).to_string();
        let body: SharedString = format!(
            "{} wants to replace the {}.\n\n{}",
            name,
            if asked.selection {
                "selection"
            } else {
                "clipboard"
            },
            preview(&asked.text, 3)
        )
        .into();
        let refusing = terminal.clone();
        let accepting = terminal.clone();
        let close = move |_: &mut Window, cx: &mut gpui::App| {
            refusing.update(cx, |view, cx| view.answer_clipboard(false, cx));
        };
        let confirm = move |_: &mut Window, cx: &mut gpui::App| {
            accepting.update(cx, |view, cx| view.answer_clipboard(true, cx));
        };
        Some(
            ConfirmDialog::new("clipboard-write", "Replace the clipboard?", body, close)
                .confirm("Copy")
                .on_confirm(confirm)
                .into_any_element(),
        )
    }
}
