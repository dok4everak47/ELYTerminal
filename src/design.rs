//! The Design window: templates that apply as you click.

use ely_gpui_component::theme::ActiveTheme;
use gpui::{
    App, AppContext, Bounds, Context, Render, Subscription, TitlebarOptions, Window, WindowBounds,
    WindowDecorations, WindowOptions, actions, px, size,
};

use crate::{
    app::APP_ID,
    settings::{Settings, SettingsStore},
    themes,
};

#[cfg(test)]
mod tests;
mod view;

actions!(terminai, [OpenDesign]);

/// Registers the Design action; the View menu opens it.
pub fn init(cx: &mut App) {
    cx.on_action(|_: &OpenDesign, cx| open_window(cx));
}

/// Opens the Design window, or brings the open one forward.
fn open_window(cx: &mut App) {
    let open = cx
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<DesignWindow>());
    if let Some(window) = open {
        log::info!("design: the window comes forward");
        if let Err(error) = window.update(cx, |_, window, _| window.activate_window()) {
            log::error!("design: the window did not come forward: {error:#}");
        }
        return;
    }
    let bounds = Bounds::centered(None, size(px(900.0), px(620.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("Design".into()),
            appears_transparent: true,
            traffic_light_position: Some(cx.theme().traffic_light_origin()),
        }),
        window_decorations: Some(WindowDecorations::Client),
        ..Default::default()
    };
    match cx.open_window(options, |window, cx| {
        window.set_app_id(APP_ID);
        cx.new(|cx| DesignWindow::new(window, cx))
    }) {
        Ok(_) => log::info!("design: the window opens"),
        Err(error) => log::error!("design: the window did not open: {error:#}"),
    }
}

/// The Design window's state.
pub struct DesignWindow {
    _settings: Subscription,
}

impl DesignWindow {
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

impl Render for DesignWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        crate::ui::apply(window, cx);
        view::render(self, window, cx)
    }
}

/// The themes the templates offer, for the view.
pub fn offered() -> &'static [themes::TerminalTheme] {
    themes::all()
}

/// Whether the settings' theme is the shipped one, so Reset rests.
pub fn is_standard(theme: &str) -> bool {
    theme == themes::default_id()
}
