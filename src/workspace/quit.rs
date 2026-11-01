use ely_gpui_component::overlays::ConfirmDialog;
use gpui::{App, Context, Window};

use crate::workspace::Workspace;

impl Workspace {
    /// Asks the window to show the quit confirmation.
    pub fn request_quit(&mut self, cx: &mut Context<Self>) {
        self.quit_requested = true;
        log::info!("app: quit confirmation shown");
        cx.notify();
    }

    /// Drops the quit confirmation.
    pub fn cancel_quit(&mut self, cx: &mut Context<Self>) {
        self.quit_requested = false;
        cx.notify();
    }

    /// The confirmation before quitting, shown while one is asked.
    pub(super) fn quit_dialog(&self, cx: &Context<Self>) -> Option<ConfirmDialog> {
        if !self.quit_requested {
            return None;
        }
        let workspace = cx.entity();
        let dialog = ConfirmDialog::new(
            "quit-confirm",
            "Quit ELYTerminal?",
            "Any open session will close.",
            move |_, cx| {
                workspace.update(cx, |this, cx| this.cancel_quit(cx));
            },
        );
        let confirmed = move |_: &mut Window, cx: &mut App| {
            log::info!("app: quit confirmed");
            cx.quit();
        };
        Some(dialog.confirm("Quit").destructive().on_confirm(confirmed))
    }
}
