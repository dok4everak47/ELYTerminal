use gpui::Context;

use crate::term::{
    consent::{self, Answer, LINES},
    find,
};

use super::TerminalView;

impl TerminalView {
    /// Answers the permission prompt the screen still shows; false when there is none to answer, a record whose prompt left the screen going with it.
    pub fn consent(&mut self, answer: Answer, cx: &mut Context<Self>) -> bool {
        if consent::blocked(&self.records).is_none() {
            log::info!(
                "terminal {}: nothing waits on a permission to answer",
                self.pty.pid
            );
            return false;
        }
        let foot = self.foot();
        let Some(offered) = consent::offered(&foot) else {
            if consent::waiting_on(&foot) {
                log::info!(
                    "terminal {}: the prompt on screen is not one this terminal reads",
                    self.pty.pid
                );
                return false;
            }
            log::info!(
                "terminal {}: no permission prompt on screen to answer; its record goes",
                self.pty.pid
            );
            self.forget_blocked(cx);
            return false;
        };
        let allows = match answer {
            Answer::Allow => offered.allow,
            Answer::Deny => offered.deny,
        };
        if !allows {
            log::info!(
                "terminal {}: the prompt on screen offers no {answer:?} in place",
                self.pty.pid
            );
            return false;
        }
        log::info!(
            "terminal {}: answers its permission prompt {answer:?}",
            self.pty.pid
        );
        // The answer is the user's input: once the screen drops the prompt, the record goes.
        self.records.note_typed();
        self.pty.write(answer.bytes());
        true
    }

    /// A blocked record goes once the user has typed and the screen no longer shows its prompt.
    pub(super) fn retire(&mut self, cx: &mut Context<Self>) {
        if !self.records.typed() || consent::blocked(&self.records).is_none() {
            return;
        }
        if consent::waiting_on(&self.foot()) {
            return;
        }
        log::info!(
            "terminal {}: its permission prompt is gone, so the record goes",
            self.pty.pid
        );
        self.forget_blocked(cx);
    }

    /// The screen's foot, where a permission prompt would stand.
    fn foot(&self) -> String {
        let term = self.pty.term.lock();
        find::tail(&term, LINES)
    }

    /// Drops the blocked records and tells the row.
    fn forget_blocked(&mut self, cx: &mut Context<Self>) {
        if self.records.answered() {
            self.restate(cx);
        }
    }
}
