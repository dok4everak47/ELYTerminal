use ely_gpui_component::forms::{Copy, Paste, SelectAll};
use gpui::{App, InteractiveElement, KeyBinding, Menu, MenuItem, OsAction, actions};

use crate::{
    about::OpenAbout,
    activity::OpenActivity,
    design::OpenDesign,
    housekeeping::OpenHousekeeping,
    launcher::OpenFolder,
    layout::OpenLayout,
    localhost::OpenLocalhost,
    models::OpenModels,
    palette::TogglePalette,
    settings::window::OpenSettings,
    skills::OpenSkills,
    term::{input::Find, zoom},
    workspace::ToggleMission,
    workspace::ToggleQuick,
    workspace::{
        CloseSession, NewSession, NextWorktree, PreviousWorktree, TogglePanel, ToggleSessions,
        Workspace,
    },
    worktree::NewWorktree,
};

actions!(terminai, [Quit, Bigger, Smaller, ResetSize, Minimize, Zoom]);

/// The PRD's menu bar.
pub fn menus() -> Vec<Menu> {
    let menu = |name: &str, items| Menu {
        name: name.to_string().into(),
        items,
        disabled: false,
    };
    vec![
        menu(
            "TermiNai",
            vec![
                MenuItem::action("About TermiNai", OpenAbout),
                MenuItem::action("Settings…", OpenSettings),
                MenuItem::separator(),
                MenuItem::action("Quit TermiNai", Quit),
            ],
        ),
        menu(
            "Shell",
            vec![
                MenuItem::action("New Session", NewSession),
                MenuItem::action("Open Folder…", OpenFolder),
                MenuItem::action("New Work Tree…", NewWorktree),
                MenuItem::action("Close Session", CloseSession),
            ],
        ),
        menu(
            "Edit",
            vec![
                MenuItem::os_action("Copy", Copy, OsAction::Copy),
                MenuItem::os_action("Paste", Paste, OsAction::Paste),
                MenuItem::os_action("Select All", SelectAll, OsAction::SelectAll),
                MenuItem::separator(),
                MenuItem::action("Find", Find),
            ],
        ),
        menu(
            "View",
            vec![
                MenuItem::action("Toggle Sessions", ToggleSessions),
                MenuItem::action("Toggle Right Panel", TogglePanel),
                MenuItem::action("Next Work Tree", NextWorktree),
                MenuItem::action("Previous Work Tree", PreviousWorktree),
                MenuItem::action("Command Palette", TogglePalette),
                MenuItem::action("Mission Control", ToggleMission),
                MenuItem::action("Quick Terminal", ToggleQuick),
                MenuItem::action("Agent Activity", OpenActivity),
                MenuItem::action("Skills", OpenSkills),
                MenuItem::action("Background", OpenHousekeeping),
                MenuItem::action("Design", OpenDesign),
                MenuItem::action("Local Models", OpenModels),
                MenuItem::action("Localhost", OpenLocalhost),
                MenuItem::action("Layout", OpenLayout),
                MenuItem::separator(),
                MenuItem::action("Bigger", Bigger),
                MenuItem::action("Smaller", Smaller),
                MenuItem::action("Reset Size", ResetSize),
            ],
        ),
        // macOS lists the open windows here itself.
        menu(
            "Window",
            vec![
                MenuItem::action("Minimize", Minimize),
                MenuItem::action("Zoom", Zoom),
            ],
        ),
    ]
}

/// Binds app commands before building their menus.
pub fn init(cx: &mut App) {
    let (quit, modifier) = if cfg!(target_os = "macos") {
        ("cmd-q", "cmd")
    } else {
        ("ctrl-shift-q", "ctrl")
    };
    cx.bind_keys([
        KeyBinding::new(quit, Quit, None),
        KeyBinding::new(&format!("{modifier}-="), Bigger, None),
        KeyBinding::new(&format!("{modifier}-+"), Bigger, None),
        KeyBinding::new(&format!("{modifier}--"), Smaller, None),
        KeyBinding::new(&format!("{modifier}-0"), ResetSize, None),
    ]);
    if cfg!(target_os = "macos") {
        cx.bind_keys([KeyBinding::new("cmd-m", Minimize, None)]);
    }
    cx.set_global(zoom::Enlarged::default());
    cx.on_action(|_: &Quit, cx| {
        // A terminal window shows the confirmation; none means settings alone, so quit now.
        let window = cx
            .active_window()
            .and_then(|window| window.downcast::<Workspace>())
            .or_else(|| {
                cx.windows()
                    .into_iter()
                    .find_map(|window| window.downcast::<Workspace>())
            });
        match window {
            Some(window) => {
                log::info!("app: quit asked; confirming");
                // A menu dispatches inside the window's own update, so this waits for it.
                cx.defer(move |cx| {
                    let _ = window.update(cx, |this, _, cx| this.request_quit(cx));
                });
            }
            None => {
                log::info!("app: quit asked, no terminal window; quitting");
                cx.quit();
            }
        }
    });
    cx.on_action(|_: &Bigger, cx| zoom::step(Some(1.0), cx));
    cx.on_action(|_: &Smaller, cx| zoom::step(Some(-1.0), cx));
    cx.on_action(|_: &ResetSize, cx| zoom::step(None, cx));
    cx.set_menus(menus());
}

/// Minimize and Zoom, which only a window answers.
pub fn window_actions<E: InteractiveElement>(root: E) -> E {
    root.on_action(|_: &Minimize, window, _| {
        log::info!("window: minimized");
        window.minimize_window();
    })
    .on_action(|_: &Zoom, window, _| {
        log::info!("window: zoomed");
        window.zoom_window();
    })
}
