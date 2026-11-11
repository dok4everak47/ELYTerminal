use std::{collections::HashSet, path::Path, time::Instant};

use ely_gpui_component::{
    buttons::{ButtonVariant, IconButton, SegmentedControl},
    lists::List,
    primitives::IconName,
    theme::{ActiveTheme, ControlSize, TextSize},
    typography::Caption,
};
use gpui::{
    AnyElement, App, Entity, FontWeight, Hsla, IntoElement, ParentElement, SharedString,
    StyleRefinement, black, div, prelude::*,
};

use super::Workspace;
use crate::{
    sessions::{
        Session,
        groups::{self, Folded, Row},
        row::{self, Renaming},
    },
    settings::{PanelTab, Settings, SettingsStore},
};

/// A header button that hides or shows a column, saved.
pub fn column_toggle(
    workspace: &Entity<Workspace>,
    (id, icon): (&'static str, IconName),
    tip: String,
    flip: fn(&mut Settings),
) -> IconButton {
    let workspace = workspace.clone();
    IconButton::new(id, icon)
        .variant(ButtonVariant::Ghost)
        .size(ControlSize::Sm)
        .tooltip(tip)
        .on_click(move |_, _, cx| workspace.update(cx, |this, cx| this.toggle(flip, cx)))
}

/// What the sessions column shows: the sessions, the one shown, and how their rows look.
pub struct Listing<'a> {
    pub workspace: &'a Entity<Workspace>,
    pub sessions: &'a [Session],
    pub active: usize,
    pub home: Option<&'a Path>,
    pub now: Instant,
    pub folded: &'a Folded,
    pub condensed: bool,
    pub editor: Option<&'a str>,
    pub renaming: Option<&'a Renaming>,
}

/// The sessions column's lines: each repository's sessions under its header while two of them share it.
pub fn list(listing: Listing<'_>, cx: &App) -> List {
    let Listing {
        workspace,
        sessions,
        active,
        home,
        now,
        folded,
        condensed,
        editor,
        renaming,
    } = listing;
    let roots: Vec<Option<&Path>> = sessions
        .iter()
        .map(|session| {
            session
                .summary
                .as_ref()
                .map(|summary| summary.root.as_path())
        })
        .collect();
    let count = sessions.len();
    let clashing: HashSet<usize> = groups::rows(&roots)
        .into_iter()
        .filter_map(|row| match row {
            groups::Row::Group(group) => Some(groups::clashing(sessions, &group)),
            groups::Row::Session(_) => None,
        })
        .fold(HashSet::new(), |mut all, clash| {
            all.extend(clash);
            all
        });
    let line = |index: usize, grouped: bool| {
        row::row(
            row::Spec {
                workspace,
                index,
                count,
                session: &sessions[index],
                active: index == active,
                home,
                now,
                condensed,
                editor,
                grouped,
                clash: clashing.contains(&index),
            },
            renaming,
            cx,
        )
    };
    let rows = [label(count, cx)].into_iter().chain(
        groups::rows(&roots)
            .into_iter()
            .enumerate()
            .flat_map(|(at, row)| {
                let mut lines = Vec::new();
                match row {
                    Row::Session(index) => lines.push(line(index, false)),
                    Row::Group(group) => {
                        let folded = folded.has(&group.root);
                        lines.push(groups::header(workspace, &group, at, folded, sessions, cx));
                        if !folded {
                            lines.extend(group.sessions.iter().map(|&index| line(index, true)));
                        }
                    }
                }
                lines
            }),
    );
    List::new().children(rows)
}

/// The column's section label: what the rows beneath are, and how many, as Tellurion's sidebar names its own.
fn label(count: usize, cx: &App) -> gpui::AnyElement {
    let theme = cx.theme();
    div()
        .flex()
        .items_baseline()
        .gap_1p5()
        .px_2()
        .pt_1()
        .pb_0p5()
        .text_size(theme.text_size(TextSize::Xs))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.colors.fg_subtle)
        .child(SharedString::from("SESSIONS"))
        .child(
            div()
                .text_color(theme.colors.fg_muted)
                .child(count.to_string()),
        )
        .into_any_element()
}

/// Shows Git, Files, Blocks, Ports or Review in the right column, as the settings keep it.
pub fn show_tab(value: &SharedString, cx: &mut App) {
    let panel = match value.as_ref() {
        "git" => PanelTab::Git,
        "files" => PanelTab::Files,
        "blocks" => PanelTab::Blocks,
        "ports" => PanelTab::Ports,
        "review" => PanelTab::Review,
        "memory" => PanelTab::Memory,
        "environment" => PanelTab::Environment,
        other => unreachable!("app: no {other} tab"),
    };
    if SettingsStore::get(cx).panel == panel {
        return;
    }
    match SettingsStore::update(cx, |settings| settings.panel = panel) {
        Ok(()) => log::info!("app: the right column shows {panel:?}"),
        Err(error) => log::error!("app: the right column stays: {error:#}"),
    }
}

/// The sessions column's ground, a shade deeper than the terminal's, as Tellurion's sidebar wears.
pub(crate) fn deep_ground(cx: &App) -> Hsla {
    let shade = if cx.theme().is_dark() { 0.18 } else { 0.05 };
    black().opacity(shade)
}

/// The right column's body: the tab switch and each panel, hidden, not dropped, so each keeps its state.
pub(crate) fn panel_body(this: &Workspace, tab: PanelTab) -> Vec<AnyElement> {
    let switch = SegmentedControl::new("panel-tab", tab.id())
        .segment("git", "Git", None)
        .segment("files", "Files", None)
        .segment("blocks", "Blocks", None)
        .segment("ports", "Ports", None)
        .segment("review", "Review", None)
        .segment("memory", "Memory", None)
        .segment("environment", "Environment", None)
        .size(ControlSize::Sm)
        .on_change(|value, _, cx| show_tab(value, cx));
    let quiet = this
        .sessions
        .get(this.active)
        .is_some_and(|session| !session.reports);
    // Git's list draws every row, so terminal output must not redraw it.
    let fill = || StyleRefinement::default().size_full();
    let body = |on: bool| {
        div()
            .flex_1()
            .min_h_0()
            .p_2()
            .when(!on, |body| body.hidden())
    };
    let mut children = vec![
        div()
            .flex()
            .justify_center()
            .px_2()
            .pt_2()
            .child(switch)
            .into_any_element(),
    ];
    if quiet {
        children.push(
            Caption::new("This shell reports no folder.")
                .px_3()
                .pt_2()
                .into_any_element(),
        );
    }
    children.push(
        body(tab == PanelTab::Git)
            .child(this.git.clone().cached(fill()))
            .into_any_element(),
    );
    children.push(
        body(tab == PanelTab::Files)
            .child(this.files.clone())
            .into_any_element(),
    );
    children.push(
        body(tab == PanelTab::Blocks)
            .child(this.blocks.clone())
            .into_any_element(),
    );
    children.push(
        body(tab == PanelTab::Ports)
            .child(this.ports.clone())
            .into_any_element(),
    );
    children.push(
        body(tab == PanelTab::Review)
            .child(this.review.clone())
            .into_any_element(),
    );
    children.push(
        body(tab == PanelTab::Memory)
            .child(this.memory.clone())
            .into_any_element(),
    );
    children.push(
        body(tab == PanelTab::Environment)
            .child(this.environment.clone())
            .into_any_element(),
    );
    children
}
