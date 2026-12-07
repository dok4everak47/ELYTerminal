//! Peek: another session's screen over the window, drawn without showing it.

use ely_gpui_component::theme::{ActiveTheme, Radius};
use gpui::{
    AnyElement, App, Context, FocusHandle, Focusable, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Styled, Subscription, Window, canvas, div, relative,
};

use super::Workspace;
use crate::{
    settings::SettingsStore,
    term::{fonts, paint, zoom},
    themes,
};

/// What a peek holds: the session it shows, and what redraws it as that session reports.
pub(super) struct Peeked {
    pub pid: usize,
    pub _watch: Subscription,
}

impl Workspace {
    /// Peeks at session `pid`: its screen over the window, taken by Escape or a press outside it.
    pub(crate) fn peek(&mut self, pid: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.index_of(pid, cx) else {
            return;
        };
        let terminal = self.sessions[index].terminal.clone();
        let watch = cx.observe(&terminal, |_, _, cx| cx.notify());
        self.peeked = Some(Peeked { pid, _watch: watch });
        let focus = self.peek_focus.clone();
        window.focus(&focus, cx);
        log::info!("workspace: peeks at session {pid}");
        cx.notify();
    }

    /// Drops the peek, and shows the session's terminal again if it stood in front.
    pub(super) fn close_peek(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(peeked) = self.peeked.take() else {
            return;
        };
        log::info!("workspace: the peek at session {} closes", peeked.pid);
        if let Some(shown) = self.sessions.get(self.active) {
            let handle = shown.terminal.read(cx).focus_handle(cx);
            window.focus(&handle, cx);
        }
        cx.notify();
    }

    /// Drops a peek whose session closed, so no focus lingers on a panel that shows nothing.
    pub(super) fn forget_closed_peek(&mut self, cx: &mut Context<Self>) {
        let gone = self
            .peeked
            .as_ref()
            .is_some_and(|peeked| self.index_of(peeked.pid, cx).is_none());
        if gone {
            if let Some(peeked) = self.peeked.take() {
                log::info!("workspace: session {} closed, so its peek goes", peeked.pid);
            }
            cx.notify();
        }
    }
}

/// The peek's panel: the session's screen in a box, its title and the key that closes it.
pub(super) fn panel(workspace: &Workspace, cx: &Context<Workspace>) -> Option<AnyElement> {
    let peeked = workspace.peeked.as_ref()?;
    let index = workspace.index_of(peeked.pid, cx)?;
    let session = &workspace.sessions[index];
    let terminal = session.terminal.clone();
    let title = session.display_title(cx).to_string();
    let colors = cx.theme().colors.clone();
    let radius = cx.theme().radius(Radius::Lg);
    let focus: FocusHandle = workspace.peek_focus.clone();
    let screen = canvas(
        move |_, _, _| (),
        move |bounds, _, window, cx| {
            let settings = SettingsStore::get(cx);
            let theme = themes::active(settings, window.appearance(), cx);
            let (frame, ink) = terminal.read(cx).screen(&theme, settings.minimum_contrast);
            let face = fonts::Face {
                family: &settings.font_family,
                fallbacks: &settings.font_fallbacks,
                ligatures: settings.ligatures,
                weight: settings.font_weight,
                bold: settings.font_weight_bold,
                cell_width: settings.cell_width,
                line_height: settings.line_height,
                points: zoom::size(cx),
            };
            match fonts::look(&face, &ink, window) {
                Ok(look) => paint::rows(&frame, &look, bounds.origin, window),
                Err(error) => log::error!("peek: {error:#}"),
            }
        },
    );
    let boxed = div()
        .w(relative(0.82))
        .h(relative(0.72))
        .flex()
        .flex_col()
        .rounded(radius)
        .border_1()
        .border_color(colors.border_strong)
        .bg(colors.bg)
        .overflow_hidden()
        .track_focus(&focus)
        .on_any_mouse_down(|_: &gpui::MouseDownEvent, _: &mut Window, cx: &mut App| {
            cx.stop_propagation()
        })
        .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
            if event.keystroke.key != "escape" {
                return;
            }
            cx.stop_propagation();
            this.close_peek(window, cx);
        }))
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .justify_between()
                .px_3()
                .py_2()
                .border_b_1()
                .border_color(colors.border)
                .child(div().text_sm().text_color(colors.fg).child(title))
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.fg_subtle)
                        .child("Escape closes it"),
                ),
        )
        .child(div().flex_1().min_h_0().overflow_hidden().child(screen));
    let backdrop = div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .bottom_0()
        .flex()
        .items_center()
        .justify_center()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, window, cx| this.close_peek(window, cx)),
        )
        .child(boxed);
    Some(backdrop.into_any_element())
}
