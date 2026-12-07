//! How the blocks panel draws.

use std::time::Instant;

use ely_gpui_component::{
    buttons::SegmentedControl,
    theme::{ActiveTheme, ControlSize, Radius},
};
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use super::{Blocks, Filter, ago, failed, select};

impl Render for Blocks {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors.clone();
        let radius = cx.theme().radius(Radius::Lg);
        let this = cx.entity();
        let now = Instant::now();
        let shown = select(&self.entries, self.shown, self.filter, &self.search);
        let count = shown.len();
        let switch = SegmentedControl::new("blocks-filter", self.filter.id())
            .segment("all", "All", None)
            .segment("failed", "Failed", None)
            .size(ControlSize::Sm)
            .on_change({
                let this = this.clone();
                move |value: &SharedString, _, cx| {
                    let filter = if value.as_ref() == "failed" {
                        Filter::Failed
                    } else {
                        Filter::All
                    };
                    this.update(cx, |blocks, cx| blocks.set_filter(filter, cx));
                }
            });
        let clear = div()
            .id("blocks-clear")
            .px_2()
            .py_1()
            .rounded(radius)
            .text_xs()
            .text_color(colors.fg_muted)
            .hover(|style| style.bg(colors.hover))
            .on_click({
                let this = this.clone();
                move |_, _, cx| this.update(cx, |blocks, cx| blocks.clear(cx))
            })
            .child("Clear");
        let header = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .text_color(colors.fg_muted)
                            .child(format!("{count} commands")),
                    )
                    .child(clear),
            )
            .child(switch)
            .child(self.query.clone());
        let failure = shown.first().filter(|block| failed(block)).map(|block| {
            let number = block.number;
            div()
                .px_3()
                .py_2()
                .rounded(radius)
                .border_1()
                .border_color(colors.danger)
                .bg(colors.danger_subtle)
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_sm().text_color(colors.danger).child(format!(
                    "Command failed · exit {}",
                    block.ended.unwrap_or(-1)
                )))
                .child(
                    div()
                        .id("blocks-show")
                        .px_2()
                        .py_1()
                        .rounded(radius)
                        .text_xs()
                        .text_color(colors.fg)
                        .bg(colors.hover)
                        .on_click({
                            let this = this.clone();
                            move |_, _, cx| {
                                this.update(cx, |blocks, cx| blocks.jump(number, cx));
                            }
                        })
                        .child("Show"),
                )
        });
        let mut rows: Vec<AnyElement> = Vec::new();
        for block in &shown {
            let number = block.number;
            let color = match block.ended {
                Some(0) => colors.success,
                Some(_) => colors.danger,
                None => colors.fg_muted,
            };
            let status = match block.ended {
                Some(code) => format!("exit {code}"),
                None => "no status".to_string(),
            };
            let text = if block.text.is_empty() {
                "Command".to_string()
            } else {
                block.text.clone()
            };
            rows.push(
                div()
                    .id(("blocks-row", number))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_2()
                    .rounded(radius)
                    .hover(|style| style.bg(colors.hover))
                    .on_click({
                        let this = this.clone();
                        let block = block.clone();
                        move |event, _, cx| {
                            let at = event.position();
                            let block = block.clone();
                            this.update(cx, |blocks, cx| blocks.ask(block, at, cx))
                        }
                    })
                    .child(div().size(px(8.)).rounded(px(4.)).bg(color))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().text_sm().text_color(colors.fg).child(text))
                            .child(div().text_xs().text_color(colors.fg_muted).child(format!(
                                "{status} · prompt {number} · {}",
                                ago(block.at, now)
                            ))),
                    )
                    .into_any_element(),
            );
        }
        if rows.is_empty() {
            rows.push(
                div()
                    .p_3()
                    .text_sm()
                    .text_color(colors.fg_muted)
                    .child("No commands yet.")
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_col()
            .size_full()
            .gap_2()
            .child(header)
            .children(failure)
            .child(
                div()
                    .id("blocks-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(rows),
            )
    }
}
