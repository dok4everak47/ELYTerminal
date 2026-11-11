//! How the environment panel draws.

use ely_gpui_component::{
    buttons::{Button, ButtonVariant},
    theme::{ActiveTheme, Radius},
    typography::Caption,
};
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, div,
};

use super::EnvironmentPanel;

/// One row of a group: a name, what it asks for and the file that named it.
fn row(
    name: &str,
    value: &str,
    source: &std::path::Path,
    colors: &ely_gpui_component::theme::Palette,
) -> impl IntoElement {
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
                .child(name.to_string()),
        )
        .child(
            div()
                .text_xs()
                .text_color(colors.accent)
                .child(value.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_xs()
                .text_color(colors.fg_muted)
                .child(Caption::new(source.display().to_string())),
        )
}

impl Render for EnvironmentPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors.clone();
        let radius = cx.theme().radius(Radius::Lg);
        let this = cx.entity();
        let mut rows: Vec<AnyElement> = Vec::new();
        if !self.tools().is_empty() {
            rows.push(
                div()
                    .pt_1()
                    .text_xs()
                    .text_color(colors.fg_muted)
                    .child("Tools this folder asks for")
                    .into_any_element(),
            );
            for tool in self.tools() {
                rows.push(
                    row(&tool.name, &tool.requested, &tool.source, &colors).into_any_element(),
                );
            }
        }
        if !self.variables().is_empty() {
            rows.push(
                div()
                    .pt_2()
                    .text_xs()
                    .text_color(colors.fg_muted)
                    .child("Variables it exports, names only")
                    .into_any_element(),
            );
            for variable in self.variables() {
                rows.push(row(&variable.name, "", &variable.source, &colors).into_any_element());
            }
        }
        if rows.is_empty() {
            rows.push(
                div()
                    .p_3()
                    .text_sm()
                    .text_color(colors.fg_muted)
                    .child("Nothing here names a tool or exports a variable.")
                    .into_any_element(),
            );
        }
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .child(div().text_sm().text_color(colors.fg_muted).child(format!(
                "{} tools · {} variables · {} files",
                self.tools().len(),
                self.variables().len(),
                self.sources().len()
            )))
            .child(
                Button::new("environment-refresh", "Refresh")
                    .variant(ButtonVariant::Ghost)
                    .on_click(move |_, _, cx| {
                        this.update(cx, |panel, cx| panel.refresh(cx));
                    }),
            );
        div()
            .flex()
            .flex_col()
            .size_full()
            .gap_2()
            .child(header)
            .child(
                div()
                    .id("environment-list")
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
}
