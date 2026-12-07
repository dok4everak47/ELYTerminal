use std::{
    borrow::Cow,
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    time::Duration,
};

use anyhow::Context as _;
use ely_gpui_component::theme::ActiveTheme;
use gpui::{
    App, AppContext, Bounds, Context, Pixels, Size, Task, TitlebarOptions, Window, WindowBounds,
    WindowDecorations, WindowHandle, WindowOptions, px, size,
};

#[cfg(target_os = "macos")]
use crate::term::mac;
use crate::{
    about, activity, blur, design, housekeeping, launcher, layout, localhost, menus, models,
    palette,
    settings::{self, KeptSession, Settings, SettingsStore},
    skills,
    term::{
        ICONS, Launch, MONO, config, input,
        shell::{ShellIntegration, launch},
        spawn,
    },
    themes, updates,
    workspace::{self, TITLE, Workspace, kept::Started},
};

/// How long the window's size holds before it is kept, so a drag saves once.
const SETTLE: Duration = Duration::from_millis(500);

/// The id the macOS bundle and Linux desktop entry share.
pub const APP_ID: &str = "com.zacharyzhang.terminai";

/// Fonts, settings, integration scripts and the chosen font, each checked before a window opens.
pub fn start(cx: &mut App) -> anyhow::Result<()> {
    cx.text_system()
        .add_fonts(vec![
            Cow::Borrowed(include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf")),
            Cow::Borrowed(include_bytes!("../assets/fonts/JetBrainsMono-Italic.ttf")),
            Cow::Borrowed(include_bytes!(
                "../assets/fonts/JetBrainsMono-BoldItalic.ttf"
            )),
            Cow::Borrowed(include_bytes!(
                "../assets/fonts/JetBrainsMonoNerdFontMono-Regular.ttf"
            )),
        ])
        .context("app: the bundled fonts failed to register")?;
    let names = cx.text_system().all_font_names();
    for family in [MONO, ICONS] {
        anyhow::ensure!(
            names.iter().any(|name| name == family),
            "app: {family} is not among the registered fonts"
        );
    }
    SettingsStore::init(cx)?;
    activity::Activity::init(cx);
    activity::init(cx);
    skills::init(cx);
    housekeeping::init(cx);
    design::init(cx);
    layout::init(cx);
    models::init(cx);
    localhost::init(cx);
    updates::start(cx);
    ShellIntegration::init(cx)?;
    // TermiNai's own terminfo, so a program that asks for it by name finds it.
    if let Some(folder) = SettingsStore::folder(cx) {
        match crate::term::terminfo::install(folder) {
            Ok(terminfo) => {
                // SAFETY: this runs before any thread of the app, and the variable is this process's.
                unsafe { std::env::set_var("TERMINFO", &terminfo) };
                log::info!("terminfo: {}", terminfo.display());
            }
            Err(error) => log::warn!("terminfo: no entry written: {error}"),
        }
    }
    input::bind_keys(cx);
    workspace::bind_keys(cx);
    about::init(cx);
    settings::window::bind_keys(cx);
    palette::bind_keys(cx);
    launcher::bind_keys(cx);
    menus::init(cx);
    cx.set_app_identity(APP_ID, TITLE);
    // A press on a notification goes to the window whose session posted it, or to a newer release's page.
    cx.on_system_notification_response(|response, cx| {
        let tag = response.tag;
        if updates::pressed(&tag, cx) {
            return;
        }
        let pressed = cx
            .windows()
            .into_iter()
            .filter_map(|window| window.downcast::<Workspace>())
            .any(|workspace| {
                workspace
                    .update(cx, |this, window, cx| this.pressed(&tag, window, cx))
                    .unwrap_or(false)
            });
        if !pressed {
            log::info!("app: notification {tag} pressed, but no session holds it");
        }
    });
    // Settings alone hold no terminal, so they go with the last one.
    cx.on_window_closed(|cx, _| {
        let windows = cx.windows();
        if !windows
            .iter()
            .any(|window| window.downcast::<Workspace>().is_some())
        {
            log::info!("app: no terminal window left; quitting");
            // The last session went with the window, so nothing is left to name.
            crate::focus::close();
            cx.quit();
        }
    })
    .detach();
    #[cfg(target_os = "macos")]
    {
        mac::repeat_held_keys();
        mac::deliver_command_key_ups()?;
    }
    #[cfg(target_os = "linux")]
    themes::omarchy::start(cx)?;
    themes::apply(cx);
    let chosen = |settings: &settings::Settings| {
        let theme = (settings.theme.clone(), settings.dark_theme.clone());
        (theme, settings.background_opacity)
    };
    let mut worn = chosen(SettingsStore::get(cx));
    cx.observe_global::<SettingsStore>(move |cx| {
        let now = chosen(SettingsStore::get(cx));
        if now != worn {
            worn = now;
            themes::apply(cx);
        }
    })
    .detach();
    Ok(())
}

/// Opens the main window with the sessions the settings kept, or one where Start in names.
pub fn open(cx: &mut App) -> anyhow::Result<WindowHandle<Workspace>> {
    let home = dirs::home_dir().context("app: no home folder")?;
    let settings = SettingsStore::get(cx);
    let (opened, active) = opening(settings, &home);
    let integration = &cx.global::<ShellIntegration>().0;
    let mut sessions = Vec::with_capacity(opened.len());
    for (folder, kept) in opened {
        let launch = launch(&settings.shell, folder, integration)?;
        sessions.push(start_session(launch, kept, settings)?);
    }
    main_window(sessions, active, cx)
}

/// Opens the main window running `launch` alone, as an example does.
pub fn open_launch(launch: Launch, cx: &mut App) -> anyhow::Result<WindowHandle<Workspace>> {
    let session = start_session(launch, None, SettingsStore::get(cx))?;
    main_window(vec![session], 0, cx)
}

/// `launch` on a pty of the settings' shape, with `kept` naming what the settings held of it.
fn start_session(
    launch: Launch,
    kept: Option<KeptSession>,
    settings: &Settings,
) -> anyhow::Result<Started> {
    let (pty, events) = spawn(&launch, (80, 24), (8, 16), config(settings))
        .with_context(|| format!("app: {} did not start", launch.cwd.display()))?;
    Ok(Started {
        pty,
        events,
        launch,
        kept,
    })
}

/// The main window with `sessions`, the one at `active` shown.
fn main_window(
    sessions: Vec<Started>,
    active: usize,
    cx: &mut App,
) -> anyhow::Result<WindowHandle<Workspace>> {
    let bounds_size = opening_size(cx);
    // macOS grows a window by a point on a side whose edge falls on a half point.
    let centered = Bounds::centered(None, bounds_size, cx);
    let bounds = Bounds::new(centered.origin.map(|at| at.round()), bounds_size);
    let background = blur::appearance(SettingsStore::get(cx));
    let least = px(*settings::WINDOW.start());
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        // No smaller than the settings keep.
        window_min_size: Some(size(least, least)),
        titlebar: Some(TitlebarOptions {
            title: Some(TITLE.into()),
            appears_transparent: true,
            traffic_light_position: Some(cx.theme().traffic_light_origin()),
        }),
        // Ely's columns draw the controls; only Linux reads this, and must not draw its own.
        window_decorations: Some(WindowDecorations::Client),
        window_background: background,
        ..Default::default()
    };
    let window = cx.open_window(options, |window, cx| {
        window.set_app_id(APP_ID);
        window
            .observe_window_appearance(|_, cx| themes::apply(cx))
            .detach();
        cx.new(|cx| {
            keep_size(window, cx);
            Workspace::new(sessions, active, window, cx)
        })
    })?;
    crate::pet::follow(window, cx);
    crate::badge::follow(cx);
    // Another program may show a session, as CodeIsland's cards do.
    crate::focus::serve(window, cx);
    log::info!(
        "app: main window open at {} by {}, blur: {background:?} on {}",
        f32::from(bounds_size.width),
        f32::from(bounds_size.height),
        std::env::consts::OS
    );
    Ok(window)
}

/// Each folder a start opens, with what the settings kept of its session, and the place shown.
fn opening(settings: &Settings, home: &Path) -> (Vec<(PathBuf, Option<KeptSession>)>, usize) {
    let mut opened = Vec::new();
    let mut active = None;
    for (index, kept) in settings.sessions.iter().enumerate() {
        let folder = PathBuf::from(&kept.folder);
        if !folder.is_dir() {
            log::warn!(
                "app: {} is gone, so its session is not restored",
                folder.display()
            );
            continue;
        }
        if index == settings.active_session {
            active = Some(opened.len());
        }
        opened.push((folder, Some(kept.clone())));
    }
    if opened.is_empty() {
        opened.push((settings.kept_folder(home), None));
    }
    (opened, active.unwrap_or(0))
}

/// The kept size, within the primary display's visible area where that is known.
fn opening_size(cx: &App) -> Size<Pixels> {
    let settings = SettingsStore::get(cx);
    let room = cx
        .primary_display()
        .map(|display| display.visible_bounds().size);
    let fit = |want: f32, side: Option<Pixels>| match side.map(f32::from) {
        Some(side) if side > 0.0 && want > side => {
            log::info!(
                "app: a kept side of {want} px passes the screen's {side}; the window takes {side}"
            );
            px(side)
        }
        _ => px(want),
    };
    size(
        fit(settings.window_width, room.map(|area| area.width)),
        fit(settings.window_height, room.map(|area| area.height)),
    )
}

/// Keeps the window's size in the settings once it settles; maximized, full screen or hidden, the size before stays.
fn keep_size(window: &mut Window, cx: &mut Context<Workspace>) {
    let settling: Rc<RefCell<Option<Task<()>>>> = Rc::default();
    let settle = move |window: &mut Window, cx: &mut Context<Workspace>| {
        let task = cx.spawn_in(window, async move |_, cx| {
            cx.background_executor().timer(SETTLE).await;
            // Read once settled: X11 marks a window maximized late, and unmaximized while hidden.
            let kept = cx.update(|window, cx| {
                if !window.is_visible() || window.is_maximized() || window.is_fullscreen() {
                    log::debug!(
                        "app: the window is hidden, maximized or full screen; its kept size stays"
                    );
                    return Ok(());
                }
                let area = window.window_bounds().get_bounds().size;
                let (width, height) = (
                    f32::from(area.width).round(),
                    f32::from(area.height).round(),
                );
                SettingsStore::update(cx, |settings| {
                    settings.window_width = width;
                    settings.window_height = height;
                })
                .with_context(|| {
                    format!("app: the window's size, {width} by {height}, is not kept")
                })
            });
            match kept {
                Ok(Ok(())) => {}
                Ok(Err(error)) => log::error!("{error:#}"),
                Err(_) => log::debug!("app: the window closed before its size settled"),
            }
        });
        settling.replace(Some(task));
    };
    let shown = settle.clone();
    cx.observe_window_bounds(window, move |_, window, cx| settle(window, cx))
        .detach();
    // A size skipped while the window hid is read again once it shows.
    cx.observe_window_visibility(window, move |_, visibility, window, cx| {
        if visibility.is_visible() {
            shown(window, cx);
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sessions::Accent;

    #[test]
    fn a_gone_folder_is_skipped_and_the_shown_session_moves_up() {
        let home = std::env::temp_dir();
        let here = home.join(format!("terminai-opening-{}", std::process::id()));
        std::fs::create_dir_all(&here).expect("a folder to open in");
        let text = here.to_str().expect("the folder is text");
        let gone = format!("terminai-gone-{}", std::process::id());
        let settings = Settings {
            sessions: vec![
                KeptSession {
                    folder: home.join(gone).display().to_string(),
                    ..Default::default()
                },
                KeptSession {
                    folder: text.to_string(),
                    title: Some("build".into()),
                    accent: Some(Accent::Amber),
                    pinned: true,
                    resume: None,
                },
            ],
            active_session: 1,
            ..Settings::default()
        };
        let (opened, active) = opening(&settings, &home);
        assert_eq!(opened.len(), 1, "the gone folder opens nothing");
        assert_eq!(opened[0].0, here);
        assert_eq!(active, 0, "the shown session moves up");
        let kept = opened[0].1.as_ref().expect("the session the settings kept");
        assert_eq!(kept.title.as_deref(), Some("build"));
        assert_eq!(kept.accent, Some(Accent::Amber));
        assert!(kept.pinned);
        std::fs::remove_dir_all(&here).expect("the folder taken away");
    }

    #[test]
    fn no_kept_session_opens_one_in_the_kept_folder() {
        let home = std::env::temp_dir();
        let settings = Settings::default();
        let (opened, active) = opening(&settings, &home);
        assert_eq!(opened.len(), 1);
        assert_eq!(opened[0].0, settings.kept_folder(&home));
        assert_eq!(active, 0);
        assert!(opened[0].1.is_none(), "a fresh session keeps nothing");
    }
}
