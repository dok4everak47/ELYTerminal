//! How the window steps while a mark or a critter moves, and the system's motion wish.

use std::time::{Duration, Instant};

use gpui::Context;

use super::Workspace;
use crate::settings::SettingsStore;

/// Whether the system asks for motion to be reduced.
pub(super) fn reduced_motion() -> bool {
    #[cfg(target_os = "macos")]
    {
        crate::term::mac::reduced_motion()
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

impl Workspace {
    /// Notes each session's mark `now`, and draws the window at each step while one shown moves.
    pub(super) fn tick(&mut self, now: Instant, cx: &mut Context<Self>) {
        let mut step: Option<Duration> = None;
        for session in &mut self.sessions {
            if let Some(one) = session.note(now, cx) {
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
