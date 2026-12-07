//! The About window: what TermiNai is, its version and the open-source pieces it stands on.

use ely_gpui_component::theme::ActiveTheme;
use gpui::{
    App, AppContext, Bounds, Context, Render, Window, WindowBounds, WindowDecorations,
    WindowOptions, actions, px, size,
};

use crate::app::APP_ID;

#[cfg(test)]
mod tests;
mod view;

actions!(terminai, [OpenAbout]);

/// The key context of the About window's content.
pub const CONTEXT: &str = "About";

/// Registers the About action; the menu opens the window, no key takes a terminal's own.
pub fn init(cx: &mut App) {
    cx.on_action(|_: &OpenAbout, cx| open_window(cx));
}

/// Opens the About window, or brings the open one forward.
fn open_window(cx: &mut App) {
    let open = cx
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<AboutWindow>());
    if let Some(window) = open {
        log::info!("about: the window comes forward");
        if let Err(error) = window.update(cx, |_, window, _| window.activate_window()) {
            log::error!("about: the window did not come forward: {error:#}");
        }
        return;
    }
    let bounds = Bounds::centered(None, size(px(560.0), px(520.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(gpui::TitlebarOptions {
            title: Some("About TermiNai".into()),
            appears_transparent: true,
            traffic_light_position: Some(cx.theme().traffic_light_origin()),
        }),
        window_decorations: Some(WindowDecorations::Client),
        ..Default::default()
    };
    match cx.open_window(options, |window, cx| {
        window.set_app_id(APP_ID);
        cx.new(|_| AboutWindow)
    }) {
        Ok(_) => log::info!("about: the window opens"),
        Err(error) => log::error!("about: the window did not open: {error:#}"),
    }
}

/// The About window's content: its identity, its pieces and where they came from.
pub struct AboutWindow;

impl Render for AboutWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        crate::ui::apply(window, cx);
        view::render(cx)
    }
}

/// The version Cargo built, as the window shows it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The app's one-line description, as Cargo holds it.
pub const DESCRIPTION: &str = env!("CARGO_PKG_DESCRIPTION");

/// A stable version's release notes, on the repository that holds the builds.
pub fn release_url(version: &str) -> Option<String> {
    let parts: Vec<&str> = version.split('.').collect();
    if parts.len() != 3
        || parts
            .iter()
            .any(|part| part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    Some(format!("{REPOSITORY}/releases/tag/v{version}"))
}

/// Where the builds and the source live.
pub const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

/// One open-source piece the app stands on.
pub struct Credit {
    pub name: &'static str,
    pub license: &'static str,
    pub url: &'static str,
}

/// The pieces a user may want to look up, in the order they are named.
pub const CREDITS: &[Credit] = &[
    Credit {
        name: "Ely GPUI Components",
        license: "MIT",
        url: "https://git.zacharyzhang.com/ZacharyZhang-NY/Ely-GPUI-Components",
    },
    Credit {
        name: "gpui-pre",
        license: "Apache-2.0",
        url: "https://crates.io/crates/gpui-pre",
    },
    Credit {
        name: "alacritty_terminal",
        license: "Apache-2.0",
        url: "https://crates.io/crates/alacritty_terminal",
    },
    Credit {
        name: "iTerm2 Color Schemes",
        license: "MIT",
        url: "https://github.com/mbadolato/iTerm2-Color-Schemes",
    },
    Credit {
        name: "JetBrains Mono",
        license: "OFL-1.1",
        url: "https://github.com/JetBrains/JetBrainsMono",
    },
    Credit {
        name: "Nerd Fonts",
        license: "MIT",
        url: "https://github.com/ryanoasis/nerd-fonts",
    },
    Credit {
        name: "Ghostty's key encoder and box drawing",
        license: "MIT",
        url: "https://github.com/ghostty-org/ghostty",
    },
];

/// What the app does, in one line per piece, as Tellurion's About names its six.
pub const HIGHLIGHTS: &[(&str, &str)] = &[
    (
        "Sessions",
        "Every agent in one column, with its living status.",
    ),
    (
        "Terminal",
        "A terminal engine on alacritty_terminal, with kitty keys and IME.",
    ),
    ("Command palette", "Every shortcut, one search away."),
    (
        "Review",
        "A snapshot at the start of each turn, and what changed since.",
    ),
    (
        "Git and Files",
        "Stage, diff, commit and browse without leaving the window.",
    ),
    (
        "Appearance",
        "Built-in themes, a wallpaper and a transparent title bar.",
    ),
];
