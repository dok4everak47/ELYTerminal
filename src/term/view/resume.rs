//! Reading the OSC 7577 reports a program makes.

use std::time::{SystemTime, UNIX_EPOCH};

use gpui::Context;

use super::{TerminalEvent, TerminalView};
use crate::term::resume::{self, Verified};

impl TerminalView {
    /// Reads a program's OSC 7577 report, taking it only with the session's token and its time.
    pub(super) fn resumed(&mut self, body: &[u8], cx: &mut Context<Self>) {
        let Ok(since) = SystemTime::now().duration_since(UNIX_EPOCH) else {
            log::error!(
                "terminal {}: the clock stands before 1970, so a resume report is dropped",
                self.pty.pid
            );
            return;
        };
        let now = since.as_secs();
        match resume::verify(body, &self.pty.token, now) {
            Ok(Verified::Record(report)) => {
                let Some(group) = resume::group(report.pid) else {
                    log::debug!(
                        "terminal {}: a resume report names pid {}, which is gone",
                        self.pty.pid,
                        report.pid
                    );
                    return;
                };
                if self.pty.foreground().ok() != Some(group) {
                    log::debug!(
                        "terminal {}: a resume report names pid {} of group {group}, not the foreground job",
                        self.pty.pid,
                        report.pid
                    );
                    return;
                }
                log::info!(
                    "terminal {}: pid {} resumes with {} arguments",
                    self.pty.pid,
                    report.pid,
                    report.argv.len()
                );
                self.resume = Some(report.clone());
                cx.emit(TerminalEvent::Resume(Some(report)));
            }
            Ok(Verified::Clear { pid }) => {
                let Some(group) = resume::group(pid) else {
                    log::debug!(
                        "terminal {}: a clear names pid {}, which is gone",
                        self.pty.pid,
                        pid
                    );
                    return;
                };
                if self.pty.foreground().ok() != Some(group) {
                    log::debug!(
                        "terminal {}: a clear names pid {} of group {group}, not the foreground job",
                        self.pty.pid,
                        pid
                    );
                    return;
                }
                if self.resume.as_ref().is_some_and(|report| report.pid != pid) {
                    log::debug!(
                        "terminal {}: a clear for pid {pid} leaves another record alone",
                        self.pty.pid
                    );
                    return;
                }
                log::info!("terminal {}: a resume record is cleared", self.pty.pid);
                self.resume = None;
                cx.emit(TerminalEvent::Resume(None));
            }
            Err(error) => log::debug!(
                "terminal {}: a resume report is ignored: {error:#}",
                self.pty.pid
            ),
        }
    }
}
