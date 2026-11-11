//! Mission Control's place in the main window: the cards, and the overlay over the content.

use std::rc::Rc;

use gpui::{Context, IntoElement};

use crate::mission::{
    Card,
    view::{Close, Pick, overlay},
};
use crate::sessions::orb::Look;

use super::Workspace;

impl Workspace {
    /// Every session as Mission Control shows it: what its row shows, its folder, and its task.
    fn mission_cards(&self, cx: &Context<Self>) -> Vec<Card> {
        let now = std::time::Instant::now();
        self.sessions
            .iter()
            .enumerate()
            .map(|(place, session)| {
                let doing = session
                    .terminal
                    .read(cx)
                    .records()
                    .shown()
                    .and_then(|(_, record)| record.title.clone().or_else(|| record.app.clone()))
                    .unwrap_or_default();
                let look = session.looks(cx);
                Card {
                    place,
                    title: session.display_title(cx).to_string(),
                    folder: Card::folder_name(&session.folder),
                    progress: match look {
                        Some(Look::Working(progress)) => progress,
                        _ => None,
                    },
                    look,
                    doing,
                    held: session
                        .unseen
                        .then(|| now.saturating_duration_since(session.unseen_at).as_secs()),
                }
            })
            .collect()
    }

    /// Shows or hides Mission Control.
    pub(super) fn toggle_mission(&mut self, cx: &mut Context<Self>) {
        self.mission = !self.mission;
        log::info!("app: Mission Control is {}", self.mission);
        cx.notify();
    }

    /// The overview over the window, its cards pressing through to the session they name.
    pub(super) fn mission_overlay(&self, cx: &Context<Self>) -> impl IntoElement {
        let cards = self.mission_cards(cx);
        let this = cx.entity();
        let picking = this.clone();
        let pick: Pick = Rc::new(move |place, window, cx| {
            picking.update(cx, |workspace: &mut Workspace, cx| {
                workspace.mission = false;
                if place < workspace.sessions.len() {
                    workspace.select(place, window, cx);
                }
            });
        });
        let close: Close = Rc::new(move |cx| {
            this.update(cx, |workspace: &mut Workspace, cx| {
                workspace.mission = false;
                cx.notify();
            });
        });
        overlay(cards, pick, close, cx)
    }
}
