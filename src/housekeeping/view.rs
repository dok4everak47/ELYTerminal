//! How the Background window draws.

use ely_gpui_component::{
    buttons::{Button, ButtonVariant},
    theme::{ActiveTheme, Radius},
    typography::Caption,
};
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, rems,
};

use super::{HousekeepingWindow, probe::name};

/// The window's content: a search, then each group's processes.
pub(super) fn render(
    window: &HousekeepingWindow,
    cx: &Context<HousekeepingWindow>,
) -> impl IntoElement {
    let colors = cx.theme().colors.clone();
    let groups = window.groups();
    let total: usize = groups.iter().map(|(_, rows)| rows.len()).sum();
    let mut rows: Vec<AnyElement> = Vec::new();
    let mut place = 0usize;
    for (kind, processes) in &groups {
        rows.push(
            div()
                .pt_2()
                .text_xs()
                .text_color(colors.fg_muted)
                .child(format!("{} · {}", kind.title(), processes.len()))
                .into_any_element(),
        );
        for process in processes {
            let at = place;
            place += 1;
            let command = process.command.clone();
            rows.push(
                div()
                    .id(("housekeeping-row", at))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded(rems(0.4))
                    .hover(|style| style.bg(colors.hover))
                    .child(
                        div()
                            .w(rems(4.0))
                            .text_xs()
                            .text_color(colors.fg_muted)
                            .child(process.pid.to_string()),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(colors.fg)
                            .child(name(&command).to_string()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(colors.fg_muted)
                            .child(Caption::new(command)),
                    )
                    .into_any_element(),
            );
        }
    }
    if let Some(error) = &window.error {
        rows.insert(
            0,
            div()
                .p_3()
                .text_sm()
                .text_color(colors.danger)
                .child(error.clone())
                .into_any_element(),
        );
    } else if rows.is_empty() {
        rows.push(
            div()
                .p_3()
                .text_sm()
                .text_color(colors.fg_muted)
                .child(if window.processes.is_empty() {
                    "Nothing is left running in the background."
                } else {
                    "No process matches the search."
                })
                .into_any_element(),
        );
    }
    let this = cx.entity();
    let header = div()
        .flex()
        .items_center()
        .gap_2()
        .child(window.query.clone())
        .child(
            div()
                .text_xs()
                .text_color(colors.fg_muted)
                .child(format!("{total} processes")),
        )
        .child(
            Button::new("housekeeping-refresh", "Refresh")
                .variant(ButtonVariant::Ghost)
                .on_click(move |_, _, cx| {
                    this.update(cx, |window, cx| window.refresh(cx));
                }),
        );
    let radius = cx.theme().radius(Radius::Lg);
    div()
        .size_full()
        .flex()
        .flex_col()
        .gap_2()
        .p_4()
        .bg(colors.bg)
        .child(header)
        .child(
            div()
                .id("housekeeping-list")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .rounded(radius)
                .border_1()
                .border_color(colors.border)
                .bg(colors.surface)
                .children(rows),
        )
}
