//! How the work tree overlay draws.

use ely_gpui_component::{
    feedback::Alert,
    primitives::Severity,
    theme::{ActiveTheme, Radius},
};
use gpui::{
    Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Render, Styled, Window,
    div, px,
};

use super::{CONTEXT, Worktree, WorktreeCancel, WorktreeConfirm};

impl Render for Worktree {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
            .on_action(cx.listener(|this, _: &WorktreeConfirm, _, cx| this.confirm(cx)))
            .on_action(cx.listener(|this, _: &WorktreeCancel, window, cx| this.close(window, cx)))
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
                            .child(div().text_sm().text_color(colors.fg).child("New work tree"))
                            .child(caption("Branch · new or existing"))
                            .child(self.branch.clone())
                            .child(caption(
                                "Folder · empty takes the one beside the repository",
                            ))
                            .child(self.folder.clone())
                            .children(self.error.clone().map(|error| {
                                Alert::new("worktree-failed", Severity::Danger, "Git says")
                                    .body(error)
                            }))
                            .child(div().text_xs().text_color(colors.fg_subtle).child(
                                if self.busy {
                                    "Making the work tree…"
                                } else {
                                    "Enter makes it · Esc closes"
                                },
                            )),
                    ),
            )
    }
}
