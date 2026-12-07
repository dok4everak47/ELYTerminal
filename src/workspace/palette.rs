//! The palette's view of the open sessions.

use gpui::{Context, Window};

use super::Workspace;
use crate::palette::SessionRow;

#[cfg(test)]
mod tests;

impl Workspace {
    /// Reads the sessions as they are and shows the palette over them.
    pub(super) fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.palette.read(cx).query();
        query.update(cx, |input, cx| input.set_text("", cx));
        let open = self.sessions.iter().map(|session| (session, false));
        let parked = self.parked.iter().map(|session| (session, true));
        let rows = open
            .chain(parked)
            .map(|(session, parked)| {
                let terminal = session.terminal.read(cx);
                let title = session.display_title(cx);
                SessionRow::new(
                    terminal.pid() as usize,
                    if parked {
                        format!("Parked · {title}")
                    } else {
                        title.to_string()
                    },
                    session.folder.display().to_string(),
                    terminal.agent.map(|agent| agent.name().to_string()),
                    session.waiting,
                )
            })
            .collect();
        self.palette.update(cx, |palette, cx| {
            palette.set_sessions(rows, cx);
            palette.toggle(window, cx)
        });
    }

    /// Shows the session `pid`, which a palette row asked for.
    pub(super) fn show_session(&mut self, pid: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.index_of(pid, cx).is_none() && self.unpark(pid, window, cx) {
            return;
        }
        let Some(index) = self.index_of(pid, cx) else {
            log::error!("palette: no session {pid} to show");
            return;
        };
        self.select(index, window, cx);
    }

    /// Shows the next session waiting on the owner, wrapped; none waits, nothing moves.
    pub(super) fn next_waiting(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let waiting: Vec<bool> = self
            .sessions
            .iter()
            .map(|session| session.waiting)
            .collect();
        let Some(index) = next(self.active, &waiting) else {
            log::debug!("app: no session waits");
            return;
        };
        self.select(index, window, cx);
    }
}

/// The place of the next waiting session after `active`, wrapped; none when none waits.
pub(super) fn next(active: usize, waiting: &[bool]) -> Option<usize> {
    let count = waiting.len();
    if count == 0 {
        return None;
    }
    (1..=count)
        .map(|step| (active + step) % count)
        .find(|&index| waiting[index])
}
