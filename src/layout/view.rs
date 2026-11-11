//! How the Layout window draws: the map, the switches and the templates.

use ely_gpui_component::{
    buttons::Button,
    forms::Switch,
    theme::{ActiveTheme, Radius},
};
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, rems};

use super::map::Part;

/// The window's content.
pub(super) fn render(
    show_sessions: bool,
    show_panel: bool,
    sessions: Switch,
    panel: Switch,
    reset: Button,
    cx: &Context<super::LayoutWindow>,
) -> impl IntoElement {
    let colors = cx.theme().colors.clone();
    let radius = cx.theme().radius(Radius::Lg);
    let map = super::map::parts(show_sessions, show_panel);
    let mut boxes: Vec<AnyElement> = Vec::new();
    for (part, visible) in map {
        let width = match part {
            Part::Terminal => rems(18.0),
            Part::Sessions | Part::Panel => rems(10.0),
        };
        let mut box_ = div()
            .w(width)
            .flex_1()
            .min_w_0()
            .h(rems(11.0))
            .rounded(radius)
            .border_1()
            .border_color(colors.border)
            .bg(if visible {
                colors.surface
            } else {
                colors.sunken
            });
        if !visible {
            box_ = box_.opacity(0.45);
        }
        boxes.push(
            box_.flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .text_color(if visible { colors.fg } else { colors.fg_muted })
                        .child(part.title().to_string()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.fg_muted)
                        .child(if visible {
                            part.detail().to_string()
                        } else {
                            "hidden".to_string()
                        }),
                )
                .into_any_element(),
        );
    }
    let title = div().text_lg().text_color(colors.fg).child("Layout");
    let note = div()
        .text_xs()
        .text_color(colors.fg_muted)
        .child("The parts the window shows; every window follows.");
    div()
        .size_full()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .bg(colors.bg)
        .child(title)
        .child(note)
        .child(
            div()
                .flex()
                .items_center()
                .gap_4()
                .h(rems(11.0))
                .children(boxes),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .pt_2()
                .border_t_1()
                .border_color(colors.border)
                .child(
                    div()
                        .text_sm()
                        .text_color(colors.fg)
                        .child("Sessions column"),
                )
                .child(sessions)
                .child(div().w(rems(2.0)))
                .child(div().text_sm().text_color(colors.fg).child("Right panel"))
                .child(panel)
                .child(div().flex_1())
                .child(reset),
        )
}
