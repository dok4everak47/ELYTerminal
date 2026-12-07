//! A program's request that the window take the grid it names.

use gpui::{Context, Window, px};

use super::TerminalView;

#[cfg(test)]
mod tests;

impl TerminalView {
    /// Asks the window to take the grid a program named, when the settings allow it and the window
    /// owns its size; the window manager owns it while the window is full screen or maximized.
    pub(super) fn resize_window(
        &mut self,
        rows: u32,
        columns: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let settings = crate::settings::SettingsStore::get(cx);
        if !settings.window_resize {
            log::debug!(
                "terminal {}: a program asked for {columns} by {rows} cells, and the settings say no",
                self.pty.pid
            );
            return;
        }
        // Full screen and maximized are gpui's own answers; a window on the display's half or
        // third grid is snapped or tiled, and the window manager owns that grid.
        let tiled = window.display(cx).is_some_and(|display| {
            let room = display.visible_bounds();
            let size = window.bounds();
            on_grid(
                f32::from(size.origin.x),
                f32::from(size.size.width),
                f32::from(room.origin.x),
                f32::from(room.size.width),
            ) && on_grid(
                f32::from(size.origin.y),
                f32::from(size.size.height),
                f32::from(room.origin.y),
                f32::from(room.size.height),
            )
        });
        if window.is_fullscreen() || window.is_maximized() || tiled {
            log::debug!(
                "terminal {}: a program asked for {columns} by {rows} cells while the window manager owns the size",
                self.pty.pid
            );
            return;
        }
        let (cell_w, cell_h) = (f32::from(self.cell.0), f32::from(self.cell.1));
        // The grid is the terminal column, and the window holds the side columns beside it.
        let sides = if settings.show_sessions {
            settings.sessions_width
        } else {
            0.0
        } + if settings.show_panel {
            settings.panel_width
        } else {
            0.0
        };
        let width = columns as f32 * cell_w + 2.0 * settings.padding_x + sides;
        let height = rows as f32 * cell_h + 2.0 * settings.padding_y;
        // A grid no display holds would ask for a surface the platform cannot make.
        let room = window
            .display(cx)
            .map(|display| display.visible_bounds().size);
        let widest = room.map_or(*crate::settings::WINDOW.end(), |size| {
            f32::from(size.width).min(*crate::settings::WINDOW.end())
        });
        let tallest = room.map_or(*crate::settings::WINDOW.end(), |size| {
            f32::from(size.height).min(*crate::settings::WINDOW.end())
        });
        if width > widest || height > tallest {
            log::warn!(
                "terminal {}: {columns} by {rows} cells take {width} by {height}, past the display's {widest} by {tallest}; left alone",
                self.pty.pid
            );
            return;
        }
        log::info!(
            "terminal {}: a program asks for {columns} by {rows} cells, the window taking {width} by {height}",
            self.pty.pid
        );
        window.resize(gpui::size(px(width), px(height)));
    }
}

/// Whether a window of `size` at `start` covers whole parts of the display's two-, three- or four-part grid.
fn on_grid(start: f32, size: f32, room_start: f32, room: f32) -> bool {
    (1..=4).any(|parts| {
        let part = room / parts as f32;
        // Snapped windows keep a title bar, so a tile may sit a few dozen pixels short; a window
        // that fills the display is exact, or maximized, which gpui says itself.
        let slack = (part * 0.08).clamp(4.0, 40.0);
        let rest = (start - room_start).rem_euclid(part);
        let aligned = rest <= slack || part - rest <= slack;
        aligned && (1..=parts).any(|span| (size - part * span as f32).abs() <= slack)
    })
}
