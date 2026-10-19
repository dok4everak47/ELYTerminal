use crate::term::{
    consent::{self, Answer, LINES},
    find,
};

use super::TerminalView;

impl TerminalView {
    /// Answers the permission prompt the screen still shows; false when there is none to answer.
    pub fn consent(&mut self, answer: Answer) -> bool {
        if consent::blocked(&self.records).is_none() {
            log::info!(
                "terminal {}: nothing waits on a permission to answer",
                self.pty.pid
            );
            return false;
        }
        let text = {
            let term = self.pty.term.lock();
            find::tail(&term, LINES)
        };
        let Some(offered) = consent::offered(&text) else {
            log::info!(
                "terminal {}: no permission prompt on screen to answer",
                self.pty.pid
            );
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
        self.pty.write(answer.bytes());
        true
    }
}
