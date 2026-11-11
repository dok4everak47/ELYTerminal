//! How the Skills window draws.

use ely_gpui_component::{
    buttons::{Button, ButtonVariant},
    theme::{ActiveTheme, Radius},
    typography::Caption,
};
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, rems,
};

use super::{SkillsWindow, grouped};

/// The window's content: a search, a header, and each group's rows.
pub(super) fn render(window: &SkillsWindow, cx: &Context<SkillsWindow>) -> impl IntoElement {
    let colors = cx.theme().colors.clone();
    let shown = window.shown();
    let mut rows: Vec<AnyElement> = Vec::new();
    let mut place = 0usize;
    for (group, skills) in grouped(&shown) {
        rows.push(
            div()
                .pt_2()
                .text_xs()
                .text_color(colors.fg_muted)
                .child(group.title().to_string())
                .into_any_element(),
        );
        for skill in skills {
            let file = skill.file();
            let at = place;
            place += 1;
            rows.push(
                div()
                    .id(("skills-row", at))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded(rems(0.4))
                    .hover(|style| style.bg(colors.hover))
                    .on_click(move |_, _, cx| {
                        let url = format!("file://{}", file.display());
                        cx.open_url(&url);
                    })
                    .child(
                        div()
                            .text_sm()
                            .text_color(colors.fg)
                            .child(skill.name.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(colors.fg_muted)
                            .child(Caption::new(if skill.summary.is_empty() {
                                skill.folder.display().to_string()
                            } else {
                                skill.summary.clone()
                            })),
                    )
                    .into_any_element(),
            );
        }
    }
    if rows.is_empty() {
        rows.push(
            div()
                .p_3()
                .text_sm()
                .text_color(colors.fg_muted)
                .child(if window.skills.is_empty() {
                    "No skills installed. The agents keep them in their skills folders."
                } else {
                    "No skill matches the search."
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
                .child(format!("{} skills", shown.len())),
        )
        .child(
            Button::new("skills-refresh", "Refresh")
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
                .id("skills-list")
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
