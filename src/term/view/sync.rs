//! Mode 2026, synchronized output: a program batches its screen updates, and the screen holds.

use std::time::{Duration, Instant};

use gpui::Context;

use crate::term::tap;

use super::TerminalView;

/// The longest a batch holds the screen: kitty's protocol shows what it has after a second.
const DEADLINE: Duration = Duration::from_secs(1);

impl TerminalView {
    /// Follows mode 2026: a batch holds the screen until the program ends it or the deadline comes.
    pub(super) fn batched(&mut self, open: bool, cx: &mut Context<Self>) {
        if !open {
            if self.batching.take().is_some() {
                log::debug!("terminal {}: a batch of screen updates ended", self.pty.pid);
            }
            return;
        }
        let began = Instant::now();
        log::debug!("terminal {}: a batch of screen updates began", self.pty.pid);
        self.batching = Some(began);
        cx.spawn(async move |view, cx| {
            cx.background_executor().timer(DEADLINE).await;
            let ended = view.update(cx, |view, cx| {
                // A later batch has its own deadline; this one ends only the batch it began with.
                if view.batching != Some(began) {
                    return;
                }
                log::warn!(
                    "terminal {}: a batch held the screen for {DEADLINE:?}",
                    view.pty.pid
                );
                view.batching = None;
                cx.notify();
            });
            if ended.is_err() {
                log::debug!("a batch's deadline outlived its session");
            }
        })
        .detach();
    }

    /// Answers `CSI ? 2026 $ p` from the hold, as DECRQM reads it: 1 while a batch stands.
    pub(super) fn answered_2026(&mut self) {
        self.pty.write(tap::sync_report(self.batching.is_some()));
    }

    /// Writes the parser's replies, less its own 2026 answer: the view answers from the hold.
    pub(super) fn forward(&mut self, text: String) {
        if text != "\x1b[?2026;2$y" {
            self.pty.write(text.into_bytes());
        }
    }
}
