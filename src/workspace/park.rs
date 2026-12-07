//! Parking: a session out of the column whose program keeps running.

use gpui::{Context, Window};

use super::Workspace;
use crate::sessions::after_close;

impl Workspace {
    /// Takes session `index`'s row away and keeps its program running; it comes back when it needs you or the palette shows it.
    pub(crate) fn park(&mut self, pid: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.index_of(pid, cx) else {
            return;
        };
        if self.rename.is_some() {
            self.finish_rename(true, false, window, cx);
        }
        if index == self.active {
            self.sessions[index].terminal.update(cx, |view, cx| {
                view.let_go(cx);
                view.set_front(false);
            });
        }
        let session = self.sessions.remove(index);
        let pid = session.terminal.read(cx).pid() as usize;
        self.shown.retain(|_, shown| *shown != pid);
        log::info!("app: session {pid} parks, its program still running");
        self.parked.push(session);
        self.menu = None;
        if self.sessions.is_empty() {
            log::info!("app: every session parks; no session stands");
            self.save_sessions(cx);
            cx.notify();
            return;
        }
        let was = index == self.active;
        self.active = after_close(self.active, index, self.sessions.len());
        self.save_sessions(cx);
        if was {
            self.select(self.active, window, cx);
        } else {
            cx.notify();
        }
    }

    /// Shows the parked session `pid` again, which the palette asked for; true when one was parked under it.
    pub(crate) fn unpark(
        &mut self,
        pid: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(index) = self
            .parked
            .iter()
            .position(|session| session.terminal.read(cx).pid() as usize == pid)
        else {
            return false;
        };
        let session = self.parked.remove(index);
        self.sessions.push(session);
        let at = self.sessions.len() - 1;
        log::info!("app: session {pid} comes back from the parked list");
        self.read_summary(at, cx);
        self.select(at, window, cx);
        true
    }
}
