use ely_gpui_component::overlays::ConfirmDialog;
use gpui::{App, Context, KeyDownEvent, Window};

use crate::workspace::Workspace;

/// Ends the app, logged, whichever way the dialog was answered.
fn quit(cx: &mut App) {
    log::info!("app: quit confirmed");
    cx.quit();
}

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

    /// Enter answers the dialog, as a default button does; a modified Enter is the program's.
    pub(super) fn quit_on_enter(
        &mut self,
        event: &KeyDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let stroke = &event.keystroke;
        if stroke.key != "enter" || stroke.modifiers.modified() {
            return;
        }
        cx.stop_propagation();
        quit(cx);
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
        let confirmed = move |_: &mut Window, cx: &mut App| quit(cx);
        Some(dialog.confirm("Quit").destructive().on_confirm(confirmed))
    }
}
