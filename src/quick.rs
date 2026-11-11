//! How the quick terminal draws: a panel over the top of the window, its own session inside.

use ely_gpui_component::theme::{ActiveTheme, Radius};
use gpui::{App, Entity, IntoElement, ParentElement, Styled, div, relative};

use crate::term::TerminalView;

/// The key that opens the quick terminal: Cmd-` on macOS, Ctrl-` elsewhere.
pub(crate) const KEY: (&str, &str) = ("cmd-`", "ctrl-`");

/// The panel over the window's top, with the session's terminal under a title.
pub(crate) fn panel(terminal: Entity<TerminalView>, title: String, cx: &App) -> impl IntoElement {
    let colors = cx.theme().colors.clone();
    let radius = cx.theme().radius(Radius::Lg);
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(relative(0.45))
        .flex()
        .flex_col()
        .p_2()
        .gap_2()
        .rounded_b(radius)
        .border_b_1()
        .border_color(colors.border_strong)
        .bg(colors.bg)
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .justify_between()
                .px_2()
                .child(div().text_xs().text_color(colors.fg_muted).child(title))
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.fg_subtle)
                        .child("The same key closes it"),
                ),
        )
        .child(div().flex_1().min_h_0().child(terminal))
}
