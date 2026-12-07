//! How the palette draws its overlay.

use ely_gpui_component::{
    primitives::{Icon, IconName},
    theme::{ActiveTheme, IconSize, Radius, TextSize},
};
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use super::{CONTEXT, Palette, PaletteCancel, PaletteConfirm, PaletteDown, PaletteUp, Pick};

impl Render for Palette {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div();
        }
        let colors = cx.theme().colors.clone();
        let radius = cx.theme().radius(Radius::Lg);
        let query_text = cx.theme().text_size(TextSize::Lg);
        let this = cx.entity();
        let mut last: Option<&str> = None;
        let mut rows: Vec<AnyElement> = Vec::new();
        for (shown, pick) in self.hits.iter().enumerate() {
            let group = self.group(*pick);
            if last != Some(group) {
                rows.push(
                    div()
                        .px_3()
                        .pt_2()
                        .pb_1()
                        .text_xs()
                        .text_color(colors.fg_muted)
                        .child(group)
                        .into_any_element(),
                );
                last = Some(group);
            }
            let chosen = Some(shown) == self.selected;
            let row = match *pick {
                Pick::Command(at) => {
                    let (_, name, _) = &self.commands[at];
                    div()
                        .id(("palette-command", at))
                        .flex()
                        .items_center()
                        .px_3()
                        .py_2()
                        .rounded(radius)
                        .when(chosen, |row| row.bg(colors.active))
                        .hover(|style| style.bg(colors.hover))
                        .on_click({
                            let this = this.clone();
                            move |_, window, cx| {
                                this.update(cx, |palette, cx| {
                                    palette.selected = Some(shown);
                                    palette.confirm(window, cx);
                                });
                            }
                        })
                        .child(div().text_sm().text_color(colors.fg).child(*name))
                        .children(self.keys[at].clone().map(|keys| {
                            div()
                                .ml_auto()
                                .text_xs()
                                .text_color(colors.fg_subtle)
                                .child(keys)
                        }))
                }
                Pick::Session(at) => {
                    let session = &self.sessions[at];
                    let title = if session.title.is_empty() {
                        session.folder.clone()
                    } else {
                        session.title.clone()
                    };
                    let detail = session.detail();
                    div()
                        .id(("palette-session", session.pid))
                        .flex()
                        .items_center()
                        .px_3()
                        .py_2()
                        .rounded(radius)
                        .when(chosen, |row| row.bg(colors.active))
                        .hover(|style| style.bg(colors.hover))
                        .on_click({
                            let this = this.clone();
                            move |_, window, cx| {
                                this.update(cx, |palette, cx| {
                                    palette.selected = Some(shown);
                                    palette.confirm(window, cx);
                                });
                            }
                        })
                        .gap_2()
                        .child(div().size(px(6.)).rounded_full().bg(if session.waiting {
                            colors.warning
                        } else {
                            colors.border
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(colors.fg)
                                        .truncate()
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(colors.fg_muted)
                                        .truncate()
                                        .child(detail),
                                ),
                        )
                }
            };
            rows.push(row.into_any_element());
        }
        if rows.is_empty() {
            rows.push(
                div()
                    .p_3()
                    .text_sm()
                    .text_color(colors.fg_muted)
                    .child("Nothing matches")
                    .into_any_element(),
            );
        }
        div()
            .absolute()
            .inset_0()
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &PaletteUp, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &PaletteDown, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &PaletteConfirm, window, cx| this.confirm(window, cx)))
            .on_action(cx.listener(|this, _: &PaletteCancel, window, cx| this.close(window, cx)))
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
                    .items_start()
                    .justify_center()
                    .size_full()
                    .pt(px(72.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .occlude()
                            .w(px(600.))
                            .max_h(px(560.))
                            .overflow_hidden()
                            .rounded(radius)
                            .border_1()
                            .border_color(colors.border)
                            .bg(colors.bg)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .mx_3()
                                    .mt_3()
                                    .mb_1()
                                    .px_3()
                                    .py_3()
                                    .rounded(radius)
                                    .border_1()
                                    .border_color(colors.border)
                                    .bg(colors.surface)
                                    .text_size(query_text)
                                    .child(
                                        Icon::new(IconName::Search)
                                            .size(IconSize::Sm)
                                            .color(colors.fg_muted),
                                    )
                                    .child(div().flex_1().min_w_0().child(self.query.clone())),
                            )
                            .child(
                                div()
                                    .id("palette-rows")
                                    .flex()
                                    .flex_col()
                                    .max_h(px(420.))
                                    .overflow_y_scroll()
                                    .track_scroll(&self.scroll)
                                    .children(rows),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px_3()
                                    .py_2()
                                    .border_t_1()
                                    .border_color(colors.border)
                                    .text_xs()
                                    .text_color(colors.fg_subtle)
                                    .child(format!(
                                        "{} result{}",
                                        self.hits.len(),
                                        if self.hits.len() == 1 { "" } else { "s" }
                                    ))
                                    .child("↑↓ choose · Enter open · Esc close"),
                            ),
                    ),
            )
    }
}
