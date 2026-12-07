//! Opening a session: where it starts, what it runs, and the launcher's ask.

use std::path::PathBuf;

use anyhow::Context as _;
use gpui::{Context, Entity, Subscription, Window};

use super::Workspace;
use crate::{
    launcher::{Launcher, LauncherEvent},
    settings::SettingsStore,
    term::{
        config,
        shell::{ShellIntegration, launch},
        spawn,
    },
};

impl Workspace {
    /// A session in `folder`, its shell typing `command` once at its first prompt.
    pub(super) fn open_session(
        &mut self,
        folder: PathBuf,
        command: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        let settings = SettingsStore::get(cx);
        let cwd = folder.clone();
        let ((pty, events), launch) =
            launch(&settings.shell, cwd, &cx.global::<ShellIntegration>().0)
                .and_then(|launch| {
                    Ok((spawn(&launch, (80, 24), (8, 16), config(settings))?, launch))
                })
                .with_context(|| format!("no session in {}", folder.display()))?;
        let index = self.sessions.len();
        self.add(pty, events, launch, window, cx);
        let Some(session) = self.sessions.get_mut(index) else {
            anyhow::bail!("app: the session in {} is not listed", folder.display());
        };
        if let Some(command) = command.clone() {
            session
                .terminal
                .update(cx, |view, _| view.type_at_prompt(command));
        }
        self.select(index, window, cx);
        self.save_sessions(cx);
        if let Some(command) = command.as_deref() {
            log::info!("app: {} runs {command:?}", folder.display());
        }
        Ok(())
    }

    /// Opens what the launcher asked for, keeping its command for the folder.
    pub(super) fn launched(
        &mut self,
        folder: PathBuf,
        command: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.open_session(folder.clone(), command.clone(), window, cx) {
            Ok(()) => {
                Self::keep_command(&folder, command.as_deref().unwrap_or_default(), cx);
            }
            Err(error) => {
                log::error!("launcher: no session in {}: {error:#}", folder.display());
                let problem = format!("{error:#}");
                self.launcher.update(cx, |launcher, cx| {
                    launcher.show_problem(&folder, command.as_deref(), &problem, window, cx)
                });
            }
        }
    }

    /// Opens a session in `folder` with the command the settings keep there.
    pub(crate) fn new_session_here(
        &mut self,
        folder: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = crate::settings::commands::key(&folder);
        let command = key
            .to_str()
            .and_then(|key| SettingsStore::get(cx).command_for(key))
            .map(str::to_string);
        match self.open_session(folder.clone(), command.clone(), window, cx) {
            Ok(()) => {}
            Err(error) => {
                log::error!("app: no session in {}: {error:#}", folder.display());
                let problem = format!("{error:#}");
                self.launcher.update(cx, |launcher, cx| {
                    launcher.show_problem(&folder, command.as_deref(), &problem, window, cx)
                });
            }
        }
    }

    /// Opens a session in `folder` running `program`, keeping it as the folder's command.
    pub(crate) fn open_agent(
        &mut self,
        folder: PathBuf,
        program: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.open_session(folder.clone(), Some(program.to_string()), window, cx) {
            Ok(()) => Self::keep_command(&folder, program, cx),
            Err(error) => {
                log::error!("app: no session in {}: {error:#}", folder.display());
                let problem = format!("{error:#}");
                self.launcher.update(cx, |launcher, cx| {
                    launcher.show_problem(&folder, Some(program), &problem, window, cx)
                });
            }
        }
    }

    /// Keeps `command` for `folder`, or drops it when empty; a store that refuses is logged.
    fn keep_command(folder: &std::path::Path, command: &str, cx: &mut Context<Self>) {
        let key = crate::settings::commands::key(folder);
        let Some(key) = key.to_str() else {
            log::error!(
                "launcher: {} is not a path text names, so its command is not kept",
                folder.display()
            );
            return;
        };
        if let Err(error) =
            SettingsStore::update(cx, |settings| settings.remember_command(key, command))
        {
            log::error!("launcher: {} keeps no command: {error:#}", key);
        }
    }

    /// Shows the launcher over the shown session's folder, and the command kept there.
    pub(super) fn open_launcher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let folder = self
            .sessions
            .get(self.active)
            .map(|session| session.folder.clone())
            .or_else(dirs::home_dir)
            .unwrap_or_default();
        let key = crate::settings::commands::key(&folder);
        let command = key
            .to_str()
            .and_then(|key| SettingsStore::get(cx).command_for(key))
            .map(str::to_string);
        self.launcher.update(cx, |launcher, cx| {
            launcher.toggle(&folder, command.as_deref(), window, cx)
        });
    }

    /// Carries what the launcher asked for to a session, keeping its command.
    pub(super) fn watch(
        launcher: &Entity<Launcher>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Subscription {
        cx.subscribe_in(
            launcher,
            window,
            |this, _, event: &LauncherEvent, window, cx| {
                let LauncherEvent::Open { folder, command } = event;
                this.launched(folder.clone(), command.clone(), window, cx);
            },
        )
    }
}
