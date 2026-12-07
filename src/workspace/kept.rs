//! The sessions open now, which the settings keep for the next start.

use std::{path::PathBuf, time::Duration};

use gpui::{Context, Window};

use super::Workspace;
use crate::{
    settings::{KeptSession, SettingsStore},
    term::{Events, Launch, Pty},
};

/// How long a change rests before the settings keep it.
const SETTLE: Duration = Duration::from_millis(500);

/// A session about to open: its pty, what it reports, its launch, and what the settings kept of it.
pub struct Started {
    pub pty: Pty,
    pub events: Events,
    pub launch: Launch,
    /// The session the settings kept, none for the first start's own.
    pub kept: Option<KeptSession>,
}

/// The folder the window's panels open on: the first session's.
pub(super) fn root(started: &[Started]) -> PathBuf {
    started
        .first()
        .expect("app: a window opens with a session")
        .launch
        .cwd
        .clone()
}

impl Workspace {
    /// Adds `started`'s sessions, each with what the settings kept of it.
    pub(super) fn open(
        &mut self,
        started: Vec<Started>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for Started {
            pty,
            events,
            launch,
            kept,
        } in started
        {
            self.add(pty, events, launch, window, cx);
            if let Some(kept) = kept {
                self.restore(kept, cx);
            }
        }
    }

    /// Gives the last session the name, accent and pin the settings kept, and resumes its program.
    fn restore(&mut self, kept: KeptSession, cx: &mut Context<Self>) {
        let Some(session) = self.sessions.last_mut() else {
            return;
        };
        session.custom = kept.title;
        session.accent = kept.accent;
        session.pinned = kept.pinned;
        let Some(report) = kept.resume else {
            return;
        };
        if let Some(cwd) = &report.cwd
            && !std::path::Path::new(cwd).is_dir()
        {
            log::warn!("app: {cwd} is no folder, so the resume command's cd will fail");
        }
        let command = crate::term::resume::command(&report, session.terminal.read(cx).quote());
        log::info!(
            "app: resumes {} arguments in {:?}",
            report.argv.len(),
            report.cwd
        );
        session
            .terminal
            .update(cx, |view, _| view.resume_with(report.clone(), command));
        session.resume = Some(report);
    }

    /// Keeps the open sessions, the shown one and its folder once they rest.
    pub(super) fn keep_sessions(&mut self, cx: &mut Context<Self>) {
        self.keeping = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SETTLE).await;
            if let Err(error) = this.update(cx, |this, cx| this.save_sessions(cx)) {
                log::error!("app: the sessions were not kept: {error:#}");
            }
        }));
    }

    /// Saves the open sessions, their order and the shown one; a folder that is no text is left out.
    pub(super) fn save_sessions(&mut self, cx: &mut Context<Self>) {
        let mut kept = Vec::with_capacity(self.sessions.len());
        let mut active = 0;
        for (index, session) in self.sessions.iter().enumerate() {
            let Some(folder) = session.folder.to_str() else {
                log::warn!(
                    "app: the folder {} is not text, so its session is not kept",
                    session.folder.display()
                );
                continue;
            };
            if index == self.active {
                active = kept.len();
            }
            kept.push(KeptSession {
                folder: folder.to_string(),
                title: session.custom.clone(),
                accent: session.accent,
                pinned: session.pinned,
                resume: session.resume.clone(),
            });
        }
        let shown = self
            .sessions
            .get(self.active)
            .and_then(|session| session.folder.to_str())
            .map(str::to_string);
        if shown.is_none()
            && let Some(session) = self.sessions.get(self.active)
        {
            log::warn!(
                "app: the shown folder {} is not text, so none is kept",
                session.folder.display()
            );
        }
        let saved = SettingsStore::update(cx, |settings| {
            settings.sessions = kept;
            settings.active_session = active;
            if let Some(folder) = shown {
                settings.last_folder = folder;
            }
        });
        match saved {
            Ok(()) => log::debug!("app: the sessions are kept"),
            Err(error) => log::error!("app: the sessions are not kept: {error:#}"),
        }
    }
}
