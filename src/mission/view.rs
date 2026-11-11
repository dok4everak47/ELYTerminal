//! How Mission Control draws: a scrim over the window, and a card a session.

use std::rc::Rc;

use ely_gpui_component::theme::{ActiveTheme, Palette, Radius};
use gpui::{
    AnyElement, App, FocusHandle, Hsla, InteractiveElement, IntoElement, ParentElement, Rems,
    StatefulInteractiveElement, Styled, Window, div, rems,
};

use crate::sessions::orb::Look;

use super::{Card, ago};

/// A press on a card, showing the session at that place.
pub(crate) type Pick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// A press outside every card, or Escape, which closes the overview.
pub(crate) type Close = Rc<dyn Fn(&mut Window, &mut App)>;

/// The colour a mark wears, from the theme's semantic four.
fn colour(look: Option<Look>, colors: &Palette) -> Hsla {
    match look {
        Some(Look::Waiting) => colors.warning,
        Some(Look::Error) => colors.danger,
        Some(Look::Done) => colors.success,
        Some(Look::Working(_)) => colors.accent,
        Some(Look::Idle) | None => colors.fg_subtle,
    }
}

/// The overview over the window: every card, in the order the overview keeps.
pub(crate) fn overlay(
    cards: Vec<Card>,
    focus: FocusHandle,
    pick: Pick,
    close: Close,
    cx: &App,
) -> impl IntoElement {
    let colors = cx.theme().colors.clone();
    let radius = cx.theme().radius(Radius::Lg);
    let count = cards.len();
    let mut boxes: Vec<AnyElement> = Vec::new();
    for card in super::ordered(&cards) {
        boxes.push(tile(card, pick.clone(), &colors, radius).into_any_element());
    }
    // It holds the keys while it stands, so what the user types never reaches the shell under it.
    div()
        .id("mission")
        .track_focus(&focus)
        .key_context("Mission")
        .absolute()
        .inset_0()
        .flex()
        .flex_col()
        .gap_3()
        .p_6()
        .bg(colors.backdrop)
        .on_click(move |_, window, cx| close(window, cx))
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_lg()
                        .text_color(colors.fg)
                        .child("Mission Control"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.fg_muted)
                        .child(format!("{count} sessions · a press shows one")),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_wrap()
                .gap_3()
                .children(boxes),
        )
}

/// One session's card: its mark, its title, what it says it does, and how long.
fn tile(card: Card, pick: Pick, colors: &Palette, radius: Rems) -> impl IntoElement {
    let place = card.place;
    let pid = card.pid;
    let doing = match (card.doing.as_str(), card.progress) {
        ("", Some(progress)) => format!("{} · {progress}%", card.state_word()),
        ("", None) => card.state_word().to_string(),
        (doing, Some(progress)) => format!("{} · {doing} · {progress}%", card.state_word()),
        (doing, None) => format!("{} · {doing}", card.state_word()),
    };
    let folder = if card.folder.is_empty() {
        String::new()
    } else {
        format!(" · {}", card.folder)
    };
    let mark = colour(card.look, colors);
    let held = card.held.map(ago);
    div()
        .id(("mission-card", pid))
        .flex()
        .flex_col()
        .gap_2()
        .w(rems(17.0))
        .h(rems(9.0))
        .p_3()
        .rounded(radius)
        .bg(colors.surface)
        .border_1()
        .border_color(colors.border)
        .hover(|style| style.bg(colors.hover))
        .on_click(move |_, window, cx| pick(pid, window, cx))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().size_2().flex_none().rounded_full().bg(mark))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_sm()
                        .text_color(colors.fg)
                        .child(card.title.clone()),
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(colors.fg_muted)
                .child(format!("{doing}{folder}")),
        )
        .child(div().text_xs().text_color(colors.fg_subtle).child(format!(
                    "session {}{}",
                    place + 1,
                    held.map(|held| format!(" · ended {held} ago"))
                        .unwrap_or_default()
                )))
}
