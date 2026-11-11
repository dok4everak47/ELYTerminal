//! How the Local Models window draws: loaded first, the rest after.

use ely_gpui_component::{
    buttons::{Button, ButtonVariant},
    theme::{ActiveTheme, Radius},
    typography::Caption,
};
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div,
};

use super::{ModelsWindow, parse::Model};

/// One row: the name, its size grains and the columns after them.
fn row(model: &Model, colors: &ely_gpui_component::theme::Palette) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        .py_1()
        .child(
            div()
                .text_sm()
                .text_color(colors.fg)
                .child(model.name.clone()),
        )
        .child(
            div()
                .flex_none()
                .text_xs()
                .text_color(colors.accent)
                .child(model.size.clone()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_xs()
                .text_color(colors.fg_muted)
                .child(Caption::new(model.rest.clone())),
        )
}

/// The window's content.
pub(super) fn render(
    window: &ModelsWindow,
    _: &mut Window,
    cx: &mut Context<ModelsWindow>,
) -> impl IntoElement {
    let colors = cx.theme().colors.clone();
    let radius = cx.theme().radius(Radius::Lg);
    let this = cx.entity();
    let mut rows: Vec<AnyElement> = Vec::new();
    if !window.loaded.is_empty() {
        rows.push(
            div()
                .pt_1()
                .text_xs()
                .text_color(colors.fg_muted)
                .child(format!("Loaded · {}", window.loaded.len()))
                .into_any_element(),
        );
        for model in &window.loaded {
            rows.push(row(model, &colors).into_any_element());
        }
    }
    let rest = window.rest();
    if !rest.is_empty() {
        rows.push(
            div()
                .pt_2()
                .text_xs()
                .text_color(colors.fg_muted)
                .child(format!("Installed · {}", rest.len()))
                .into_any_element(),
        );
        for model in &rest {
            rows.push(row(model, &colors).into_any_element());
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
                .child(if window.installed.is_empty() && window.reading.is_none() {
                    "No models here, or no ollama."
                } else {
                    "Reading ollama…"
                })
                .into_any_element(),
        );
    }
    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_lg().text_color(colors.fg).child("Local Models"))
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.fg_muted)
                        .child("What ollama has on this Mac; nothing is pulled or sent."),
                ),
        )
        .child(
            Button::new("models-refresh", "Refresh")
                .variant(ButtonVariant::Ghost)
                .on_click(move |_, window, cx| {
                    this.update(cx, |window_, cx| window_.refresh(window, cx));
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
                .id("models-list")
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
