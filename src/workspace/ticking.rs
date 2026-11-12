//! How the window steps while a mark or a critter moves, and the system's motion wish.

use std::time::{Duration, Instant};

use gpui::Context;

use super::Workspace;
use crate::{sessions::groups, settings::SettingsStore};

/// The system's wish about motion: known on macOS, where AppKit answers.
pub(super) fn reduced_motion() -> Option<bool> {
    #[cfg(target_os = "macos")]
    {
        Some(crate::term::mac::reduced_motion())
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

impl Workspace {
    /// Notes each session's mark `now`, and draws the window at each step while one shown moves.
    pub(super) fn tick(&mut self, now: Instant, sigil_shown: bool, cx: &mut Context<Self>) {
        // What the column draws: a group's rows only while the group is open, as `column::list` decides.
        let visible: Vec<bool> = {
            let keys: Vec<groups::Key> = self.sessions.iter().map(groups::Key::from).collect();
            let mut visible = vec![false; self.sessions.len()];
            for group in groups::groups(&keys) {
                if !self.folded.has(&group.root) {
                    for &index in &group.sessions {
                        visible[index] = true;
                    }
                }
            }
            visible
        };
        let mut step: Option<Duration> = None;
        for (index, session) in self.sessions.iter_mut().enumerate() {
            if let Some(one) = session.note(now, cx, visible[index], sigil_shown) {
                step = Some(step.map_or(one, |step| step.min(one)));
            }
        }
        let step = step.filter(|_| SettingsStore::get(cx).show_sessions);
        if self.ticking.as_ref().map(|(step, _)| *step) == step {
            return;
        }
        log::debug!(
            "app: status marks {}",
            if step.is_some() { "move" } else { "rest" }
        );
        self.ticking = step.map(|step| {
            (
                step,
                cx.spawn(async move |this, cx| {
                    loop {
                        cx.background_executor().timer(step).await;
                        if this.update(cx, |_, cx| cx.notify()).is_err() {
                            break;
                        }
                    }
                }),
            )
        });
    }
}
