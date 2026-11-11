//! How the Localhost window draws: each project, then its servers.

use ely_gpui_component::{
    buttons::{Button, ButtonVariant},
    theme::{ActiveTheme, Radius},
    typography::Caption,
};
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, rems,
};

use super::{LocalhostWindow, scan::url};

/// The window's content.
pub(super) fn render(window: &LocalhostWindow, cx: &Context<LocalhostWindow>) -> impl IntoElement {
    let colors = cx.theme().colors.clone();
    let radius = cx.theme().radius(Radius::Lg);
    let this = cx.entity();
    let mut rows: Vec<AnyElement> = Vec::new();
    let mut place = 0usize;
    for project in window.projects() {
        rows.push(
            div()
                .pt_2()
                .px_2()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.fg_muted)
                        .child(project.name.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_xs()
                        .text_color(colors.fg_subtle)
                        .child(Caption::new(
                            project
                                .folder
                                .as_ref()
                                .map(|folder| folder.display().to_string())
                                .unwrap_or_default(),
                        )),
                )
                .into_any_element(),
        );
        for server in &project.servers {
            let at = place;
            place += 1;
            let port = server.port;
            let command = server.command.clone();
            rows.push(
                div()
                    .id(("localhost-row", at))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded(rems(0.4))
                    .hover(|style| style.bg(colors.hover))
                    .on_click(move |_, _, cx| cx.open_url(&url(port)))
                    .child(
                        div()
                            .flex_none()
                            .w(rems(4.5))
                            .text_sm()
                            .text_color(colors.accent)
                            .child(format!(":{port}")),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_sm()
                            .text_color(colors.fg)
                            .child(Caption::new(command)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_xs()
                            .text_color(colors.fg_muted)
                            .child(server.pid.to_string()),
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
                .child(if window.reading.is_some() {
                    "Reading what listens…"
                } else {
                    "Nothing is listening on a local port."
                })
                .into_any_element(),
        );
    }
    let count = window.servers.len();
    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_lg().text_color(colors.fg).child("Localhost"))
                .child(div().text_xs().text_color(colors.fg_muted).child(format!(
                    "{count} listening, grouped by the folder they run in; a press opens one."
                ))),
        )
        .child(
            Button::new("localhost-refresh", "Refresh")
                .variant(ButtonVariant::Ghost)
                .on_click(move |_, _, cx| {
                    this.update(cx, |window, cx| window.refresh(cx));
                }),
        );
    div()
        .size_full()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .bg(colors.bg)
        .child(header)
        .child(
            div()
                .id("localhost-list")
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
