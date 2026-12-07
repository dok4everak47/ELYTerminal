//! The interface's scale: one rem for every window, from the settings.

use gpui::{App, Pixels, Window, px};

use crate::settings::SettingsStore;

/// The rem `scale` gives the interface, 16 points at 1.
pub fn rem(scale: f32) -> Pixels {
    px(16.0 * scale)
}

/// Sets `window`'s rem to the settings' Interface scale, laying the window out again when it moves.
pub fn apply(window: &mut Window, cx: &App) {
    let rem = rem(SettingsStore::get(cx).ui_scale);
    if window.rem_size() != rem {
        window.set_rem_size(rem);
        window.refresh();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scale_moves_the_rem_with_it() {
        assert_eq!(rem(1.0), px(16.));
        assert_eq!(rem(1.25), px(20.));
        assert_eq!(rem(0.8), px(12.8));
    }
}
