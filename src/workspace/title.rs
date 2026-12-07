//! The window's title.

use gpui::{App, Window};

use super::{TITLE, Workspace};

impl Workspace {
    /// The shown session's title, or the app's name while its program names none.
    pub(super) fn title(&self, cx: &App) -> String {
        self.sessions.get(self.active).map_or_else(
            || TITLE.to_string(),
            |session| session.display_title(cx).to_string(),
        )
    }

    pub(super) fn retitle(&self, window: &mut Window, cx: &App) {
        let title = self.title(cx);
        if window.window_title() != title {
            log::debug!("app: the title is {title:?}");
            window.set_window_title(&title);
        }
    }
}
