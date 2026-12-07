use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use gpui::{AppContext, Context, EntityId, Window};

use super::Workspace;
use crate::{
    git,
    sessions::title,
    settings::{PanelTab, SettingsStore},
    term::{State, TerminalEvent},
};

impl Workspace {
    /// What session `id`'s terminal reported.
    pub(super) fn session_event(
        &mut self,
        id: EntityId,
        event: &TerminalEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self
            .sessions
            .iter()
            .position(|session| session.terminal.entity_id() == id)
        else {
            if self.parked_event(id, event, window, cx) {
                return;
            }
            self.quick_event(id, event, window, cx);
            return;
        };
        let session = &mut self.sessions[index];
        // Every event the dashboard counts is noted here, shown session or hidden.
        if let Some(kind) = crate::activity::kind(event) {
            crate::activity::Activity::note(cx, kind);
        }
        match event {
            TerminalEvent::Title(title) => session.title = title::clean_title(title),
            TerminalEvent::Folder(folder) => {
                session.folder.clone_from(folder);
                session.reports = true;
                if index == self.active {
                    self.files.update(cx, |files, cx| files.show(folder, cx));
                    self.git.update(cx, |git, cx| git.show(folder, cx));
                    self.review.update(cx, |review, cx| review.show(folder, cx));
                    self.memory.update(cx, |memory, cx| memory.show(folder, cx));
                    self.environment
                        .update(cx, |panel, cx| panel.show(folder, cx));
                    self.keep_sessions(cx);
                    // A dev server started while the command ran, so the Ports list reads again.
                    if SettingsStore::get(cx).panel == PanelTab::Ports {
                        self.ports.update(cx, |ports, cx| ports.shown(cx));
                    }
                }
            }
            TerminalEvent::Resume(report) => {
                if session.resume != *report {
                    log::info!(
                        "app: session {} resumes with {} arguments",
                        index + 1,
                        report.as_ref().map_or(0, |report| report.argv.len())
                    );
                }
                session.resume = report.clone();
            }
            TerminalEvent::Bell if index != self.active => {
                if !session.bell {
                    log::debug!("app: a bell in hidden session {}", index + 1);
                }
                session.bell = true;
            }
            TerminalEvent::Bell => {}
            // A hidden session's marks follow the state its row shows, so one session counts once: waiting while it waits on you, its dot while it finished unseen. Any other state, and no state at all, is evidence of neither, so both go — a mark that stuck would keep counting a session that is no longer in it.
            TerminalEvent::Shows(state) if index != self.active => {
                let waits = *state == Some(State::Blocked);
                if waits && !session.waiting {
                    log::debug!("app: hidden session {} waits", index + 1);
                }
                session.waiting = waits;
                if *state == Some(State::Done) {
                    if !session.unseen {
                        log::debug!("app: hidden session {} is done", index + 1);
                    }
                    session.mark_unseen(std::time::Instant::now());
                } else {
                    session.unseen = false;
                }
            }
            TerminalEvent::Shows(_) => {}
            // Its row reads the agent off the terminal itself; the notify below draws it.
            TerminalEvent::Agent(_) => {}
            TerminalEvent::Block(block) => self.blocks.update(cx, |blocks, cx| {
                blocks.push(id, block.clone(), cx);
            }),
            TerminalEvent::Exited(status) => {
                let pid = session.terminal.read(cx).pid();
                log::info!("app: session {pid}'s program ended, {status}");
                self.close(index, window, cx);
                return;
            }
        }
        // An agent turn started, here or hidden: its working tree is snapshotted, as Tellurion's review keeps.
        if let TerminalEvent::Shows(Some(State::Working)) = event {
            let session = &self.sessions[index];
            if !session.folder.as_os_str().is_empty() {
                let (folder, title) = (session.folder.clone(), session.title.clone());
                self.review
                    .update(cx, |review, cx| review.turn(folder, title, cx));
            }
        }
        if matches!(event, TerminalEvent::Folder(_)) {
            self.read_summary(index, cx);
        }
        if index == self.active {
            self.retitle(window, cx);
        }
        cx.notify();
    }

    /// Reads session `index`'s folder in git, off the main thread.
    /// What a parked session reported: its program leaving ends it, and an agent that needs you brings it back.
    fn parked_event(
        &mut self,
        id: EntityId,
        event: &TerminalEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(index) = self
            .parked
            .iter()
            .position(|session| session.terminal.entity_id() == id)
        else {
            return false;
        };
        match event {
            TerminalEvent::Exited(_) => {
                let session = self.parked.remove(index);
                let pid = session.terminal.read(cx).pid();
                log::info!("app: parked session {pid}'s program ended, so it goes");
                cx.notify();
            }
            TerminalEvent::Shows(Some(State::Blocked) | Some(State::Done)) => {
                let pid = self.parked[index].terminal.read(cx).pid() as usize;
                log::info!("app: parked session {pid} needs you, so it comes back");
                self.unpark(pid, window, cx);
            }
            _ => {}
        }
        true
    }

    pub(super) fn read_summary(&mut self, index: usize, cx: &mut Context<Self>) {
        let folder = self.sessions[index].folder.clone();
        let id = self.sessions[index].terminal.entity_id();
        let asked = folder.clone();
        let read = cx.background_spawn(async move {
            let summary = git::summary(&folder);
            let files = git::changes_file_set(&folder);
            (summary, files)
        });
        let task = cx.spawn(async move |this, cx| {
            let (summary, files) = read.await;
            this.update(cx, |this, cx| {
                this.note_summary(id, &asked, summary, files, cx)
            })
            .ok();
        });
        self.sessions[index].reading = task;
    }

    /// Notes what session `id`'s folder holds in git now; a read of a folder it has since left is dropped, so a slow one never speaks over a newer one.
    fn note_summary(
        &mut self,
        id: EntityId,
        asked: &Path,
        read: anyhow::Result<Option<git::Summary>>,
        files: anyhow::Result<Option<HashSet<PathBuf>>>,
        cx: &mut Context<Self>,
    ) {
        let summary = match read {
            Ok(summary) => summary,
            Err(error) => {
                log::error!("app: a session reports no Git summary: {error:#}");
                None
            }
        };
        // A failed read keeps the files it had, so a transient git failure drops no clash until the next prompt.
        let files = match files {
            Ok(files) => Some(files),
            Err(error) => {
                log::error!("app: a session reports no Git files: {error:#}");
                None
            }
        };
        let Some(session) = self
            .sessions
            .iter_mut()
            .find(|session| session.terminal.entity_id() == id)
        else {
            return;
        };
        if session.folder != asked {
            log::debug!(
                "app: a read of {} lands after the session left it for {}; dropped",
                asked.display(),
                session.folder.display()
            );
            return;
        }
        let files = files.unwrap_or_else(|| session.files.clone());
        if session.summary == summary && session.files == files {
            return;
        }
        if let Some(summary) = &summary {
            log::debug!(
                "app: a session is on {}, {} ahead and {} behind",
                summary.branch,
                summary.ahead,
                summary.behind
            );
        }
        session.summary = summary;
        session.files = files;
        // A summary that lands after the session was shown moves its work tree's memory to the root it names.
        if self
            .sessions
            .get(self.active)
            .is_some_and(|session| session.terminal.entity_id() == id)
        {
            let pid = self.sessions[self.active].terminal.read(cx).pid() as usize;
            self.remember(self.active, pid);
        }
        cx.notify();
    }

    /// A press on notification `tag`: its session hears of it and shows, unless it asked not to; false when no session here posted it.
    pub fn pressed(&mut self, tag: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let found = self
            .sessions
            .iter()
            .enumerate()
            .find_map(|(index, session)| {
                let focus = session.terminal.update(cx, |view, _| view.pressed(tag))?;
                Some((index, focus))
            });
        let Some((index, focus)) = found else {
            return false;
        };
        if focus {
            cx.activate(true);
            window.activate_window();
            self.select(index, window, cx);
        }
        true
    }
}
