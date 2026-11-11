//! How the About window draws.

use ely_gpui_component::{
    buttons::{Button, ButtonVariant},
    theme::{ActiveTheme, Radius},
    typography::Caption,
};
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div,
};

use super::{AboutWindow, CREDITS, DESCRIPTION, HIGHLIGHTS, REPOSITORY, VERSION, release_url};

/// The window's content: identity, highlights, credits and the two links.
pub(super) fn render(cx: &Context<AboutWindow>) -> impl IntoElement {
    let colors = cx.theme().colors.clone();
    let radius = cx.theme().radius(Radius::Lg);
    let heading = div()
        .flex()
        .flex_col()
        .items_center()
        .gap_1()
        .child(
            div()
                .text_2xl()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(colors.fg)
                .child("TermiNai"),
        )
        .child(
            div()
                .text_sm()
                .text_color(colors.fg_muted)
                .child(format!("Version {VERSION} · {DESCRIPTION}")),
        );
    let mut cards: Vec<AnyElement> = Vec::new();
    for (title, body) in HIGHLIGHTS {
        cards.push(
            div()
                .flex_1()
                .min_w_0()
                .p_3()
                .rounded(radius)
                .border_1()
                .border_color(colors.border)
                .bg(colors.surface)
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .text_color(colors.fg)
                        .child((*title).to_string()),
                )
                .child(
                    Caption::new(*body)
                        .text_color(colors.fg_muted)
                        .into_any_element(),
                )
                .into_any_element(),
        );
    }
    let mut grid: Vec<AnyElement> = Vec::new();
    let mut cards = cards.into_iter();
    while let Some(first) = cards.next() {
        grid.push(
            div()
                .flex()
                .items_stretch()
                .gap_2()
                .children(std::iter::once(first).chain(cards.next()))
                .into_any_element(),
        );
    }
    let mut credits: Vec<AnyElement> = Vec::new();
    for credit in CREDITS {
        credits.push(
            div()
                .flex()
                .items_center()
                .gap_1()
                .text_xs()
                .text_color(colors.fg_muted)
                .child(credit.name.to_string())
                .child("·".to_string())
                .child(credit.license.to_string())
                .into_any_element(),
        );
    }
    let links = div()
        .flex()
        .items_center()
        .justify_center()
        .gap_2()
        .child(
            Button::new("about-repository", "Source")
                .variant(ButtonVariant::Outline)
                .on_click(move |_, _, cx| cx.open_url(REPOSITORY)),
        )
        .children(release_url(VERSION).map(|url| {
            Button::new("about-release", "Release notes")
                .variant(ButtonVariant::Ghost)
                .on_click(move |_, _, cx| cx.open_url(&url))
        }));
    div()
        .key_context(super::CONTEXT)
        .size_full()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .bg(colors.bg)
        .child(heading)
        .child(
            div()
                .id("about-highlights")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_2()
                .children(grid),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.fg_muted)
                        .child("Built with".to_string()),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_x_3()
                        .gap_y_1()
                        .children(credits),
                )
                .child(links)
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.fg_subtle)
                        .child("MIT · no telemetry · no account".to_string()),
                ),
        )
}
