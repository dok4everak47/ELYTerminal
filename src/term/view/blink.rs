//! The cursor's blink: one task on the terminal's beat, drawing only while it blinks.

use gpui::{Context, Task};

use super::{BLINK, TerminalView};

impl TerminalView {
    /// Blinks the cursor while a program asks for it; the task ends with the view.
    pub(super) fn blink(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |view, cx| {
            loop {
                cx.background_executor().timer(BLINK).await;
                let ticked = view.update(cx, |view, cx| {
                    if view.blinking {
                        view.shown = !view.shown;
                        cx.notify();
                    }
                });
                if ticked.is_err() {
                    break;
                }
            }
        })
    }
}
