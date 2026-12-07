//! The row menu's way into herdr: the pane of the agent a row shows.

use gpui::{App, Context, Entity};

use super::Workspace;
use crate::term::{status::HERDR, view::TerminalView};

/// Whether `terminal`'s row wears a herdr agent, so its menu may show that agent's pane.
pub(super) fn shown(terminal: &Entity<TerminalView>, cx: &App) -> bool {
    terminal
        .read(cx)
        .records()
        .shown()
        .is_some_and(|(id, _)| id.starts_with(HERDR))
}

impl Workspace {
    /// Asks herdr to show the pane of the agent session `pid`'s row shows, when herdr runs there.
    pub(crate) fn focus_herdr(&mut self, pid: usize, cx: &mut Context<Self>) {
        let Some(index) = self.index_of(pid, cx) else {
            return;
        };
        let terminal = self.sessions[index].terminal.clone();
        let Some(pane) = terminal
            .read(cx)
            .records()
            .shown()
            .and_then(|(id, _)| id.strip_prefix(HERDR).map(str::to_owned))
        else {
            log::debug!("workspace: session {pid} shows no herdr agent to follow");
            return;
        };
        terminal.update(cx, |view, cx| view.focus_herdr(pane, cx));
    }
}
