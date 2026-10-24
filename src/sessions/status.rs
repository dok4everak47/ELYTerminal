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

/// The agent a session's row names: the app a report named, the foreground's, or herdr's.
pub fn agent(session: &Session, cx: &App) -> Option<Agent> {
    let view = session.terminal.read(cx);
    pick(view.report_group, view.report_app.as_deref(), view.agent).or_else(|| herdr(view))
}

/// The agent the session names: one that reports itself through OSC 7501 wins over the foreground detector, since a launcher may front a backend it cannot name.
fn pick(report: Option<i32>, app: Option<&str>, foreground: Option<Agent>) -> Option<Agent> {
    resolve(report, app).or_else(|| foreground)
}

/// herdr's agent in the record its row shows.
fn herdr(view: &crate::term::TerminalView) -> Option<Agent> {
    let (id, record) = view.records().shown()?;
    herdr_record(id, record.app.as_deref(), view.herdr)
}

/// The agent a report's app names, kept apart from its record, which typing consumes; the hook names a group only while it leads.
fn resolve(report: Option<i32>, app: Option<&str>) -> Option<Agent> {
    report?;
    app.and_then(Agent::named)
}

/// The agent the record a row shows names, when herdr put it there: herdr passes no OSC 7501 on.
fn herdr_record(id: &str, app: Option<&str>, herdr: bool) -> Option<Agent> {
    (herdr && id.starts_with(crate::term::status::HERDR))
        .then(|| app.and_then(Agent::named))
        .flatten()
}

#[test]
fn a_reports_app_names_its_agent() {
    assert_eq!(
        resolve(Some(7), Some("hermes")),
        Some(Agent::Hermes),
        "its record gone, as typing leaves it"
    );
    assert_eq!(
        resolve(None, Some("hermes")),
        None,
        "no group names nothing"
    );
    assert_eq!(resolve(Some(7), Some("no-such-app")), None);
}

#[test]
fn a_report_outranks_the_foreground_launcher() {
    // dsh-tui (DeepSeek) fronts Hermes, which reports itself; the row names Hermes, not DeepSeek.
    assert_eq!(
        pick(Some(7), Some("hermes"), Some(Agent::DeepSeek)),
        Some(Agent::Hermes)
    );
    // With no report, the foreground detector still names the agent.
    assert_eq!(
        pick(Some(7), None, Some(Agent::Claude)),
        Some(Agent::Claude)
    );
    // A report that names no agent leaves the foreground alone.
    assert_eq!(
        pick(Some(7), Some("no-such-app"), Some(Agent::Claude)),
        Some(Agent::Claude)
    );
    // No report and no foreground name nothing.
    assert_eq!(pick(None, None, None), None);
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
