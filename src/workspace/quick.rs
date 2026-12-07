//! The quick terminal: one scratch session over the window, opened by a key.

use gpui::{Context, Focusable, IntoElement, Window};

use crate::{
    quick,
    sessions::Session,
    settings::{SettingsStore, StartIn},
    term::{TerminalEvent, config, shell::ShellIntegration, shell::launch, spawn},
};

use super::Workspace;

impl Workspace {
    /// Shows or hides the quick terminal, starting its session the first time.
    pub(super) fn toggle_quick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(session) = &self.quick {
            self.quick_open = !self.quick_open;
            log::info!("app: the quick terminal is {}", self.quick_open);
            let open = self.quick_open;
            session.terminal.update(cx, |view, _| view.set_front(open));
            if open {
                let handle = session.terminal.read(cx).focus_handle(cx);
                window.focus(&handle, cx);
            } else if let Some(shown) = self.sessions.get(self.active) {
                shown.terminal.update(cx, |view, _| view.set_front(true));
                let handle = shown.terminal.read(cx).focus_handle(cx);
                window.focus(&handle, cx);
            }
            cx.notify();
            return;
        }
        let Some(session) = self.start_quick(window, cx) else {
            return;
        };
        session.terminal.update(cx, |view, _| view.set_front(true));
        let handle = session.terminal.read(cx).focus_handle(cx);
        self.quick = Some(session);
        self.quick_open = true;
        window.focus(&handle, cx);
        log::info!("app: the quick terminal starts");
        cx.notify();
    }

    /// Starts the quick session in home or the shown session's folder, as `Start in` says.
    fn start_quick(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Session> {
        let Some(home) = dirs::home_dir() else {
            log::error!("app: no home folder, so no quick terminal");
            return None;
        };
        let settings = SettingsStore::get(cx);
        let folder = match settings.start_in {
            StartIn::Home => home,
            StartIn::Session => self
                .sessions
                .get(self.active)
                .map_or(home, |session| session.folder.clone()),
            StartIn::Closed => self.last_closed.clone().unwrap_or(home),
            StartIn::Last => settings.kept_folder(&home),
        };
        let started = launch(&settings.shell, folder, &cx.global::<ShellIntegration>().0)
            .and_then(|launch| Ok((spawn(&launch, (80, 24), (8, 16), config(settings))?, launch)));
        match started {
            Ok(((pty, events), launch)) => Some(self.session_of(pty, events, launch, window, cx)),
            Err(error) => {
                log::error!("app: no quick terminal: {error:#}");
                None
            }
        }
    }

    /// What the quick session reported: its title and folder, and its end, which drops it.
    pub(super) fn quick_event(
        &mut self,
        id: gpui::EntityId,
        event: &TerminalEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self
            .quick
            .as_mut()
            .filter(|session| session.terminal.entity_id() == id)
        else {
            return;
        };
        match event {
            TerminalEvent::Title(title) => {
                session.title = crate::sessions::title::clean_title(title)
            }
            TerminalEvent::Folder(folder) => session.folder.clone_from(folder),
            TerminalEvent::Exited(status) => {
                log::info!("app: the quick terminal's program ended, {status}");
                self.quick = None;
                self.quick_open = false;
                // Its view held the keys: they go back to the session still drawn under it.
                if let Some(shown) = self.sessions.get(self.active) {
                    let handle = shown.terminal.read(cx).focus_handle(cx);
                    window.focus(&handle, cx);
                }
            }
            _ => {}
        }
        cx.notify();
    }

    /// The panels over the content: Mission Control, and the quick terminal.
    pub(super) fn overlays(&self, cx: &Context<Self>) -> Vec<gpui::AnyElement> {
        // The overview covers the window: the quick terminal keeps running, but stops drawing under it.
        if self.mission {
            return vec![self.mission_overlay(cx).into_any_element()];
        }
        let mut panels: Vec<gpui::AnyElement> = panel(self, cx).into_iter().collect();
        panels.extend(super::peek::panel(self, cx));
        panels.extend(self.clipboard_ask(cx));
        panels
    }
}

/// The title the quick terminal's header wears.
pub(super) fn title(session: &Session, cx: &gpui::App) -> String {
    let named = session.display_title(cx);
    if named.is_empty() {
        "Quick terminal".to_string()
    } else {
        format!("Quick terminal · {named}")
    }
}

/// Renders the quick terminal's panel, if there is one to show.
pub(super) fn panel(workspace: &Workspace, cx: &gpui::App) -> Option<gpui::AnyElement> {
    let session = workspace.quick.as_ref().filter(|_| workspace.quick_open)?;
    Some(quick::panel(session.terminal.clone(), title(session, cx), cx).into_any_element())
}
