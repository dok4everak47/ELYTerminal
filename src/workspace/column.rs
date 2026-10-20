use std::{path::Path, time::Instant};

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
        self, Session,
        groups::{self, Folded, Row},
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

/// The sessions column's lines: each repository's sessions under its header while two of them share it.
pub fn list(
    workspace: &Entity<Workspace>,
    sessions: &[Session],
    active: usize,
    home: Option<&Path>,
    now: Instant,
    folded: &Folded,
    cx: &App,
) -> List {
    let roots: Vec<Option<&Path>> = sessions
        .iter()
        .map(|session| {
            session
                .summary
                .as_ref()
                .map(|summary| summary.root.as_path())
        })
        .collect();
    let rows = groups::rows(&roots)
        .into_iter()
        .enumerate()
        .flat_map(|(at, row)| {
            let mut lines = Vec::new();
            match row {
                Row::Session(index) => lines.push(sessions::row(
                    workspace,
                    index,
                    &sessions[index],
                    index == active,
                    home,
                    now,
                    cx,
                )),
                Row::Group(group) => {
                    let folded = folded.has(&group.root);
                    lines.push(groups::header(workspace, &group, at, folded, sessions, cx));
                    if !folded {
                        lines.extend(group.sessions.iter().map(|&index| {
                            sessions::row(
                                workspace,
                                index,
                                &sessions[index],
                                index == active,
                                home,
                                now,
                                cx,
                            )
                        }));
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
