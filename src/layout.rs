//! The Layout window: a map of the terminal window, and which parts it shows.

use ely_gpui_component::{
    buttons::{Button, ButtonVariant},
    forms::Switch,
    theme::ActiveTheme,
};
use gpui::{
    App, AppContext, Bounds, Context, Render, Subscription, TitlebarOptions, Window, WindowBounds,
    WindowDecorations, WindowOptions, actions, px, size,
};

use crate::{
    app::APP_ID,
    settings::{Settings, SettingsStore},
};

pub mod map;
#[cfg(test)]
mod tests;
mod view;

actions!(terminai, [OpenLayout]);

/// Registers the Layout action; the View menu opens it.
pub fn init(cx: &mut App) {
    cx.on_action(|_: &OpenLayout, cx| open_window(cx));
}

/// Opens the Layout window, or brings the open one forward.
fn open_window(cx: &mut App) {
    let open = cx
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<LayoutWindow>());
    if let Some(window) = open {
        log::info!("layout: the window comes forward");
        if let Err(error) = window.update(cx, |_, window, _| window.activate_window()) {
            log::error!("layout: the window did not come forward: {error:#}");
        }
        return;
    }
    let bounds = Bounds::centered(None, size(px(760.0), px(540.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("Layout".into()),
            appears_transparent: true,
            traffic_light_position: Some(cx.theme().traffic_light_origin()),
        }),
        window_decorations: Some(WindowDecorations::Client),
        ..Default::default()
    };
    match cx.open_window(options, |window, cx| {
        window.set_app_id(APP_ID);
        cx.new(|cx| LayoutWindow::new(window, cx))
    }) {
        Ok(_) => log::info!("layout: the window opens"),
        Err(error) => log::error!("layout: the window did not open: {error:#}"),
    }
}

/// The Layout window's state.
pub struct LayoutWindow {
    _settings: Subscription,
}

impl LayoutWindow {
    fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = cx.observe_global::<SettingsStore>(|_, cx| cx.notify());
        Self {
            _settings: settings,
        }
    }
}

/// Applies a change to the settings, as the Settings window does.
fn set(cx: &mut App, change: String, edit: impl FnOnce(&mut Settings)) {
    let mut next = SettingsStore::get(cx).clone();
    edit(&mut next);
    if next == *SettingsStore::get(cx) {
        return;
    }
    match SettingsStore::update(cx, |settings| *settings = next) {
        Ok(()) => log::info!("settings: {change}"),
        Err(error) => log::error!("settings: refused {change}: {error:#}"),
    }
}

impl Render for LayoutWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        crate::ui::apply(window, cx);
        let this = cx.entity();
        let settings = SettingsStore::get(cx).clone();
        let sessions = Switch::new("layout-sessions", settings.show_sessions).on_change({
            let this = this.clone();
            move |on, _, cx| {
                set(cx, format!("sessions column is {on}"), |settings| {
                    settings.show_sessions = on;
                });
                this.update(cx, |_, cx| cx.notify());
            }
        });
        let panel = Switch::new("layout-panel", settings.show_panel).on_change({
            let this = this.clone();
            move |on, _, cx| {
                set(cx, format!("right panel is {on}"), |settings| {
                    settings.show_panel = on;
                });
                this.update(cx, |_, cx| cx.notify());
            }
        });
        let reset = Button::new("layout-reset", "Reset")
            .variant(ButtonVariant::Ghost)
            .disabled(settings.show_sessions && settings.show_panel)
            .on_click(move |_, _, cx| {
                set(cx, "layout is standard".into(), |settings| {
                    settings.show_sessions = true;
                    settings.show_panel = true;
                });
                this.update(cx, |_, cx| cx.notify());
            });
        view::render(
            settings.show_sessions,
            settings.show_panel,
            sessions,
            panel,
            reset,
            cx,
        )
    }
}
