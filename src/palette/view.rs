//! How the palette draws its overlay.

use ely_gpui_component::theme::{ActiveTheme, Radius};
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use super::{CONTEXT, Palette, PaletteCancel, PaletteConfirm, PaletteDown, PaletteUp};

impl Render for Palette {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div();
        }
        let colors = cx.theme().colors.clone();
        let radius = cx.theme().radius(Radius::Lg);
        let this = cx.entity();
        let mut last: Option<&str> = None;
        let mut rows: Vec<AnyElement> = Vec::new();
        for (shown, &at) in self.hits.iter().enumerate() {
            let (group, name, _) = &self.commands[at];
            if last != Some(*group) {
                rows.push(
                    div()
                        .px_3()
                        .pt_2()
                        .pb_1()
                        .text_xs()
                        .text_color(colors.fg_muted)
                        .child(*group)
                        .into_any_element(),
                );
                last = Some(*group);
            }
            let chosen = Some(shown) == self.selected;
            rows.push(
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
                    .into_any_element(),
            );
        }
        if rows.is_empty() {
            rows.push(
                div()
                    .p_3()
                    .text_sm()
                    .text_color(colors.fg_muted)
                    .child("No commands")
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
                    .items_center()
                    .justify_center()
                    .size_full()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .w(px(560.))
                            .max_h(px(420.))
                            .overflow_hidden()
                            .rounded(radius)
                            .border_1()
                            .border_color(colors.border)
                            .bg(colors.bg)
                            .child(self.query.clone())
                            .child(div().flex().flex_col().children(rows)),
                    ),
            )
    }
}
