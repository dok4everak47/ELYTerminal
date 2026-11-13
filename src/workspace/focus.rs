//! `terminai focus`: a request from another program shows the session it names.

use gpui::{App, Context, Window};

use super::Workspace;
use crate::focus::{Listed, Reply, Request, Seat, System, pick};

impl Workspace {
    /// Shows the session `request` names, for a caller outside the app, and says what it did.
    pub(crate) fn focus_request(
        &mut self,
        request: &Request,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Reply {
        if request.list {
            return Reply::listed(self.listed(cx));
        }
        let seats = self.seats(cx);
        let index = match pick(request, &seats, &System) {
            Ok(index) => index,
            Err(why) => {
                log::info!("focus: a request came to nothing: {why:?}");
                return Reply::refused(why);
            }
        };
        cx.activate(true);
        window.activate_window();
        self.select(index, window, cx);
        log::info!("focus: session {} shown from outside", index + 1);
        Reply::shown(index)
    }

    /// Every open session, as `terminai list` names it: its terminal, its folder, the title its
    /// row wears and whether the window shows it.
    fn listed(&self, cx: &App) -> Vec<Listed> {
        self.sessions
            .iter()
            .enumerate()
            .map(|(index, session)| Listed {
                tty: session.terminal.read(cx).tty().map(str::to_owned),
                folder: session.folder.to_string_lossy().into_owned(),
                title: session.display_title(cx).to_owned(),
                focused: index == self.active,
            })
            .collect()
    }

    /// Every open session, as a caller names it: its program, its terminal and its folder.
    fn seats(&self, cx: &App) -> Vec<Seat> {
        self.sessions
            .iter()
            .map(|session| {
                let view = session.terminal.read(cx);
                Seat {
                    pid: view.pid(),
                    tty: view.tty().map(str::to_owned),
                    folder: session.folder.to_string_lossy().into_owned(),
                }
            })
            .collect()
    }
}
