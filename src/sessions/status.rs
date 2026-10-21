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

/// The agent a session's row names: the foreground's, herdr's, or the app its report named while that group leads.
pub fn agent(session: &Session, cx: &App) -> Option<Agent> {
    let view = session.terminal.read(cx);
    if let Some(agent) = view.agent.or_else(|| herdr(view)) {
        return Some(agent);
    }
    resolve(
        None,
        view.report_group,
        view.foreground_group,
        view.report_app.as_deref(),
    )
}

/// herdr's agent in the record its row shows.
fn herdr(view: &crate::term::TerminalView) -> Option<Agent> {
    let (id, record) = view.records().shown()?;
    herdr_record(id, record.app.as_deref(), view.herdr)
}

/// The agent a foreground names, else a report's app kept apart from its record, which typing consumes.
fn resolve(
    direct: Option<Agent>,
    report: Option<i32>,
    foreground: Option<i32>,
    app: Option<&str>,
) -> Option<Agent> {
    direct.or_else(|| {
        let same = report.is_some() && report == foreground;
        same.then(|| app.and_then(Agent::named)).flatten()
    })
}

/// The agent the record a row shows names, when herdr put it there: herdr passes no OSC 7501 on.
fn herdr_record(id: &str, app: Option<&str>, herdr: bool) -> Option<Agent> {
    (herdr && id.starts_with(crate::term::status::HERDR))
        .then(|| app.and_then(Agent::named))
        .flatten()
}

#[test]
fn a_reports_app_lasts_until_its_group_leaves() {
    assert_eq!(
        resolve(None, Some(7), Some(7), Some("hermes")),
        Some(Agent::Hermes),
        "its record gone, as typing leaves it"
    );
    assert_eq!(
        resolve(None, Some(7), Some(8), Some("hermes")),
        None,
        "the shell leads after exit"
    );
    assert_eq!(resolve(None, None, None, Some("hermes")), None);
    assert_eq!(
        resolve(Some(Agent::Claude), Some(7), Some(8), Some("hermes")),
        Some(Agent::Claude)
    );
}

#[test]
fn herdr_s_record_names_its_agent_only_inside_herdr() {
    assert_eq!(
        herdr_record("herdr:w1:p1", Some("codex"), true),
        Some(Agent::Codex)
    );
    assert_eq!(herdr_record("herdr:w1:p1", Some("codex"), false), None);
    assert_eq!(herdr_record("", Some("codex"), true), None);
    assert_eq!(herdr_record("herdr:w1:p1", None, true), None);
}
