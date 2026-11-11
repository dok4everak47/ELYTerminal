//! How the ports panel draws.

use ely_gpui_component::{
    buttons::{Button, ButtonVariant},
    theme::{ActiveTheme, ControlSize, Radius},
};
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use super::Ports;

impl Render for Ports {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors.clone();
        let radius = cx.theme().radius(Radius::Lg);
        let this = cx.entity();
        let refresh = Button::new("ports-refresh", "Refresh")
            .variant(ButtonVariant::Ghost)
            .size(ControlSize::Sm)
            .on_click(move |_, _, cx| {
                this.update(cx, |ports, cx| ports.refresh(cx));
            });
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_sm()
                    .text_color(colors.fg_muted)
                    .child(format!("{} listening", self.entries.len())),
            )
            .child(refresh);
        let mut rows: Vec<AnyElement> = Vec::new();
        for entry in &self.entries {
            let port = entry.port;
            let chip = |label: &'static str, color| {
                div()
                    .px_1()
                    .rounded(radius)
                    .text_xs()
                    .text_color(color)
                    .child(label)
            };
            let (label, color) = if entry.container {
                ("container", colors.info)
            } else {
                ("local", colors.fg_muted)
            };
            rows.push(
                div()
                    .id(("ports-row", entry.pid))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded(radius)
                    .hover(|style| style.bg(colors.hover))
                    .on_click(move |_, _, cx| {
                        cx.open_url(&format!("http://localhost:{port}"));
                    })
                    .child(
                        div()
                            .w(px(52.))
                            .text_sm()
                            .text_color(colors.fg)
                            .child(port.to_string()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_sm()
                            .text_color(colors.fg_muted)
                            .child(entry.command.clone()),
                    )
                    .child(chip(label, color))
                    .into_any_element(),
            );
        }
        if rows.is_empty() {
            let text = self
                .error
                .clone()
                .unwrap_or_else(|| SharedString::from("Nothing is listening."));
            rows.push(
                div()
                    .p_3()
                    .text_sm()
                    .text_color(if self.error.is_some() {
                        colors.danger
                    } else {
                        colors.fg_muted
                    })
                    .child(text)
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_col()
            .size_full()
            .gap_2()
            .child(header)
            .child(
                div()
                    .id("ports-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(rows),
            )
    }
}
