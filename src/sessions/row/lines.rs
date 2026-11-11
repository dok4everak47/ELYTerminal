//! A row's lines: the folder, its git, and what the session does, each on its own line, as Tellurion lays its sidebar out.

use ely_gpui_component::{
    primitives::{Icon, IconName},
    theme::{ActiveTheme, IconSize, TextSize},
};
use gpui::{AnyElement, App, FontWeight, IntoElement, ParentElement, Styled, div, prelude::*};

/// What a row's lines say, each gathered where it is drawn.
pub struct Facts<'a> {
    /// The session's folder, `""` while it reports none.
    pub path: &'a str,
    pub title: &'a str,
    pub branch: Option<&'a str>,
    pub ahead: u32,
    pub behind: u32,
    pub added: u32,
    pub removed: u32,
    /// How long the state has lasted.
    pub clock: Option<&'a str>,
    /// The last thing the agent did.
    pub action: Option<&'a str>,
    pub agent: Option<&'a str>,
    /// Whether the row wears its shortcut badge, which the first line keeps room for.
    pub shortcut: bool,
    /// Whether the title draws bold, a bell or a wait on you.
    pub strong: bool,
}

/// The card's text: the folder, its git, and the doings, on three lines.
pub fn body(facts: Facts<'_>, cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_0p5()
        .min_w_0()
        .flex_1()
        .child(location(&facts, cx))
        .children((!facts.path.is_empty()).then(|| git(&facts, cx)))
        .child(doings(&facts, false, cx))
        .into_any_element()
}

/// The condensed card's lines: the folder and its git, and the title alone.
pub fn condensed(facts: Facts<'_>, cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_0p5()
        .min_w_0()
        .flex_1()
        .child(location(&facts, cx))
        .children((!facts.path.is_empty()).then(|| git(&facts, cx)))
        .child(doings(&facts, true, cx))
        .into_any_element()
}

/// The first line: the folder, the home of it as `~`, alone on its line.
fn location(facts: &Facts<'_>, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let alone = facts.path.is_empty();
    div()
        .min_w_0()
        .truncate()
        .text_size(theme.text_size(TextSize::Md))
        .text_color(theme.colors.fg)
        .when(facts.shortcut, |line| line.pr_8())
        .child(if alone {
            facts.title.to_string()
        } else {
            facts.path.to_string()
        })
        .into_any_element()
}

/// The second line: the branch, its lead on the upstream, and the changes, each its own place.
fn git(facts: &Facts<'_>, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let branch = facts.branch.map(|branch| {
        div()
            .flex()
            .items_center()
            .gap_0p5()
            .flex_1()
            .min_w_0()
            .child(
                Icon::new(IconName::GitBranch)
                    .size(IconSize::Sm)
                    .color(theme.colors.info),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(theme.colors.info)
                    .child(branch.to_string()),
            )
    });
    let lead = (facts.ahead > 0 || facts.behind > 0).then(|| {
        let count = |icon: IconName, at: u32, color: gpui::Hsla| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap_0p5()
                .text_color(color)
                .child(Icon::new(icon).size(IconSize::Sm).color(color))
                .child(at.to_string())
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .children(
                (facts.ahead > 0)
                    .then(|| count(IconName::ArrowUp, facts.ahead, theme.colors.success)),
            )
            .children(
                (facts.behind > 0)
                    .then(|| count(IconName::ArrowDown, facts.behind, theme.colors.danger)),
            )
    });
    // One line, the branch giving way: a wrap would push the counts out of the card, where none shows them.
    div()
        .flex()
        .items_center()
        .gap_1()
        .min_w_0()
        .text_size(theme.text_size(TextSize::Md))
        .children(branch)
        .children(lead)
        .children(diff(facts.added, facts.removed, cx))
        .into_any_element()
}

/// The third line: the title, and what the session does — how long, the last tool, the agent.
fn doings(facts: &Facts<'_>, condensed: bool, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let clock = (!condensed).then_some(facts.clock).flatten().map(|clock| {
        div()
            .flex()
            .items_center()
            .gap_0p5()
            .flex_none()
            .child(
                Icon::new(IconName::Clock)
                    .size(IconSize::Sm)
                    .color(theme.colors.fg_subtle),
            )
            .child(clock.to_string())
    });
    let action = (!condensed)
        .then_some(facts.action)
        .flatten()
        .map(|action| {
            div()
                .min_w_0()
                .truncate()
                .font_family(theme.mono_family.clone())
                .child(action.to_string())
        });
    let agent = (!condensed).then_some(facts.agent).flatten();
    div()
        .flex()
        .items_center()
        .gap_1p5()
        .min_w_0()
        .text_size(theme.text_size(TextSize::Md))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_color(if facts.strong {
                    theme.colors.fg
                } else {
                    theme.colors.fg_muted
                })
                .when(facts.strong, |line| line.font_weight(FontWeight::SEMIBOLD))
                .child(facts.title.to_string()),
        )
        .children(clock)
        .children(action)
        .children(agent.map(|agent| agent.to_string()))
        .into_any_element()
}

/// The changes as two chips, additions on a green one, removals on a red, so each reads at a glance.
fn diff(added: u32, removed: u32, cx: &App) -> Option<AnyElement> {
    if added == 0 && removed == 0 {
        return None;
    }
    let theme = cx.theme();
    let chip = |color: gpui::Hsla, subtle: gpui::Hsla, text: String| {
        div()
            .flex_none()
            .px_0p5()
            .rounded_full()
            .bg(subtle)
            .text_color(color)
            .child(text)
    };
    Some(
        div()
            .flex()
            .items_center()
            .gap_1()
            .flex_none()
            .children((added > 0).then(|| {
                chip(
                    theme.colors.success,
                    theme.colors.success_subtle,
                    format!("+{added}"),
                )
            }))
            .children((removed > 0).then(|| {
                chip(
                    theme.colors.danger,
                    theme.colors.danger_subtle,
                    format!("-{removed}"),
                )
            }))
            .into_any_element(),
    )
}
