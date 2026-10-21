//! A session row's leading mark: its orb, or its agent's critter, and the one hover they share.

use std::time::Instant;

use ely_gpui_component::primitives::Tooltip;
use ely_gpui_component::theme::{ActiveTheme, IconSize};
use gpui::{AnyElement, App, ParentElement, Styled, div, prelude::*, rems};

use super::{
    Session, hover,
    orb::{self, Look},
};
use crate::term::Agent;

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

/// The agent a session's row names: the foreground's, else its report's app while that group leads.
pub fn agent(session: &Session, cx: &App) -> Option<Agent> {
    let view = session.terminal.read(cx);
    view.agent.or_else(|| {
        let same = view.report_group.is_some() && view.report_group == view.foreground_group;
        reported(
            same,
            view.records()
                .shown()
                .and_then(|(id, _)| view.records().app(id)),
        )
    })
}

/// The agent a report's app names, while the group that sent it still leads.
fn reported(same: bool, app: Option<&str>) -> Option<Agent> {
    same.then(|| app.and_then(Agent::named)).flatten()
}

#[test]
fn a_report_names_its_agent_only_while_its_group_leads() {
    assert_eq!(reported(true, Some("hermes")), Some(Agent::Hermes));
    assert_eq!(
        reported(false, Some("hermes")),
        None,
        "the shell leads after exit"
    );
    assert_eq!(reported(true, Some("unknown")), None);
}
