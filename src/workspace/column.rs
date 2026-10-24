use std::{collections::HashSet, path::Path, time::Instant};

use ely_gpui_component::{
    buttons::{ButtonVariant, IconButton},
    lists::List,
    primitives::IconName,
    theme::ControlSize,
};
use gpui::{App, Entity, ParentElement, SharedString};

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
    let files = groups::sets(sessions);
    let clashing: HashSet<usize> = groups::rows(&roots)
        .into_iter()
        .filter_map(|row| match row {
            groups::Row::Group(group) => Some(groups::clashing(&files, &group)),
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
    let rows = groups::rows(&roots)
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
        });
    List::new().children(rows)
}

/// Shows Git or Files in the right column, as the settings keep it.
pub fn show_tab(value: &SharedString, cx: &mut App) {
    let panel = match value.as_ref() {
        "git" => PanelTab::Git,
        "files" => PanelTab::Files,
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
