use ely_gpui_component::{
    buttons::{Button, ButtonVariant},
    i18n,
    overlays::Dialog,
    theme::{ActiveTheme, Radius, TextSize},
};
use gpui::{
    AnyElement, App, Context, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Role,
    StatefulInteractiveElement, Styled, Window, div, px, rems,
};

use crate::workspace::Workspace;

/// Ends the app, logged, whichever way the dialog was answered.
fn quit(cx: &mut App) {
    log::info!("app: quit confirmed");
    // The socket goes with the app, so the next start binds without a stale one.
    crate::focus::close();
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
        self.save_sessions(cx);
        quit(cx);
    }

    /// The confirmation before quitting, its Quit button ringed as the button Enter presses.
    pub(super) fn quit_dialog(&self, cx: &Context<Self>) -> Option<AnyElement> {
        if !self.quit_requested {
            return None;
        }
        let theme = cx.theme();
        let message = "Any open session will close.";
        let cancel = i18n::text(cx, "dialog.cancel", &[]);
        // The ring stands 2px off the button and is 2px thick, so its radius grows by both.
        let ring = theme.colors.focus;
        let mut ring_radius = theme.radius(Radius::Md);
        ring_radius += rems(0.25);
        let closing = cx.entity();
        let quitting = cx.entity();
        let dialog = Dialog::new("quit-confirm", "Quit TermiNai?", move |_, cx| {
            closing.update(cx, |this, cx| this.cancel_quit(cx));
        })
        .child(
            div()
                .id("quit-said")
                .role(Role::Label)
                .aria_label(message)
                .pt_1p5()
                .text_size(theme.text_size(TextSize::Sm))
                .text_color(theme.colors.fg_muted)
                .child(message),
        )
        .action(move |close| {
            Button::new("quit-cancel", cancel)
                .variant(ButtonVariant::Ghost)
                .on_click(move |_, window, cx| close(window, cx))
        })
        .action(move |close| {
            div()
                .p(px(2.0))
                .rounded(ring_radius)
                .border_2()
                .border_color(ring)
                .child(
                    Button::new("quit-accept", "Quit")
                        .variant(ButtonVariant::Danger)
                        .on_click(move |_, window, cx| {
                            close(window, cx);
                            quitting.update(cx, |this, cx| this.save_sessions(cx));
                            quit(cx);
                        }),
                )
        });
        Some(dialog.into_any_element())
    }
}
