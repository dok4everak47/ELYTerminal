//! How the launcher draws its overlay.

use ely_gpui_component::theme::{ActiveTheme, Radius};
use gpui::{
    Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Render, Styled, Window,
    div, px,
};

use super::{CONTEXT, Launcher, LauncherCancel, LauncherConfirm};

impl Render for Launcher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::ui::apply(window, cx);
        if !self.open {
            return div();
        }
        let colors = cx.theme().colors.clone();
        let radius = cx.theme().radius(Radius::Lg);
        let caption = |text: &str| {
            div()
                .text_xs()
                .text_color(colors.fg_muted)
                .child(text.to_string())
        };
        div()
            .absolute()
            .inset_0()
            .key_context(CONTEXT)
            .on_action(
                cx.listener(|this, _: &LauncherConfirm, window, cx| this.confirm(window, cx)),
            )
            .on_action(cx.listener(|this, _: &LauncherCancel, window, cx| this.close(window, cx)))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .bg(colors.backdrop.opacity(0.5))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| this.close(window, cx)),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size_full()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .occlude()
                            .gap_3()
                            .w(px(560.))
                            .p_4()
                            .rounded(radius)
                            .border_1()
                            .border_color(colors.border)
                            .bg(colors.bg)
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(colors.fg)
                                    .child("Open a session"),
                            )
                            .child(caption("Folder"))
                            .child(self.folder.clone())
                            .child(caption("Command · typed into the shell once, optional"))
                            .child(self.command.clone())
                            .children(self.error.clone().map(|error| {
                                div().text_xs().text_color(colors.danger).child(error)
                            }))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(colors.fg_subtle)
                                    .child("Enter opens · Esc closes"),
                            ),
                    ),
            )
    }
}
