//! The colour a session's row wears down its left edge, as its menu sets it.

use ely_gpui_component::theme::ActiveTheme;
use gpui::{App, Hsla};
use serde::{Deserialize, Serialize};

/// A row's accent, each from Ely's palette so it follows the theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Accent {
    Blue,
    Green,
    Amber,
    Red,
    Graphite,
}

impl Accent {
    /// Every accent a menu offers, in order.
    pub const ALL: [Accent; 5] = [
        Accent::Blue,
        Accent::Green,
        Accent::Amber,
        Accent::Red,
        Accent::Graphite,
    ];

    /// Its name in the menu.
    pub fn name(self) -> &'static str {
        match self {
            Accent::Blue => "Blue",
            Accent::Green => "Green",
            Accent::Amber => "Amber",
            Accent::Red => "Red",
            Accent::Graphite => "Graphite",
        }
    }

    /// Its colour in the theme the app wears now.
    pub fn color(self, cx: &App) -> Hsla {
        let colors = &cx.theme().colors;
        match self {
            Accent::Blue => colors.info,
            Accent::Green => colors.success,
            Accent::Amber => colors.warning,
            Accent::Red => colors.danger,
            Accent::Graphite => colors.fg_muted,
        }
    }
}
