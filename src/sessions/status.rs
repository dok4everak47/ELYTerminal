//! A session row's leading mark: its orb, or its agent's critter, and the one hover they share.

use std::time::Instant;

use ely_gpui_component::primitives::Tooltip;
use ely_gpui_component::theme::{ActiveTheme, IconSize};
use gpui::{AnyElement, App, ParentElement, Styled, div, prelude::*, rems};

use super::{
    Session, hover,
    orb::{self, Look},
};

/// The session's mark: its look's dots in its state's color; hover lists the records.
pub(super) fn mark(session: &Session, now: Instant, cx: &App) -> Option<AnyElement> {
    let (look, since) = session.look?;
    let theme = cx.theme();
    let colors = &theme.colors;
    let color = match look {
        Look::Working(_) => colors.info,
        Look::Waiting => colors.warning,
        Look::Error => colors.danger,
        Look::Done => colors.success,
        Look::Idle => colors.fg_muted,
    };
    // Every mark takes a 24-pixel box, so the title stays put as the state changes.
    let orb = div()
        .size(theme.icon_size(IconSize::Xl))
        .flex()
        .items_center()
        .justify_center()
        .child(orb::lattice(look, color, now, since));
    Some(tipped(session, orb.into_any_element(), cx))
}

/// `child` in the box that hovers the session's records as they stand.
pub(super) fn tipped(session: &Session, child: AnyElement, cx: &App) -> AnyElement {
    let pid = session.terminal.read(cx).pid() as usize;
    // Hover reads the records as they stand, so an open one follows them, and scrolls within the window.
    let watched = session.terminal.downgrade();
    let tip = Tooltip::rich(move |window, cx| {
        let lines = watched.upgrade().map_or_else(Vec::new, |terminal| {
            let view = terminal.read(cx);
            hover(view.records(), view.ended().filter(|&code| code != 0))
        });
        let room = window.viewport_size().height - rems(3.).to_pixels(window.rem_size());
        div()
            .id("session-hover")
            .max_h(room)
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .children(lines)
            .into_any_element()
    });
    div()
        .id(("session-status", pid))
        .hoverable_tooltip(tip)
        .child(child)
        .into_any_element()
}
