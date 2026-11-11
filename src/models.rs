//! The Local Models window: what this Mac has, read from `ollama`'s own tables.

use ely_gpui_component::theme::ActiveTheme;
use gpui::{
    App, AppContext, Bounds, Context, Render, Subscription, Task, TitlebarOptions, Window,
    WindowBounds, WindowDecorations, WindowOptions, actions, px, size,
};

use crate::app::APP_ID;

pub mod parse;
#[cfg(test)]
mod tests;
mod view;

use parse::Model;

actions!(terminai, [OpenModels]);

/// Registers the Local Models action; the View menu opens it.
pub fn init(cx: &mut App) {
    cx.on_action(|_: &OpenModels, cx| open_window(cx));
}

/// Opens the Local Models window, or brings the open one forward.
fn open_window(cx: &mut App) {
    let open = cx
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<ModelsWindow>());
    if let Some(window) = open {
        log::info!("models: the window comes forward");
        if let Err(error) = window.update(cx, |_, window, _| window.activate_window()) {
            log::error!("models: the window did not come forward: {error:#}");
        }
        return;
    }
    let bounds = Bounds::centered(None, size(px(860.0), px(580.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("Local Models".into()),
            appears_transparent: true,
            traffic_light_position: Some(cx.theme().traffic_light_origin()),
        }),
        window_decorations: Some(WindowDecorations::Client),
        ..Default::default()
    };
    match cx.open_window(options, |window, cx| {
        window.set_app_id(APP_ID);
        cx.new(|cx| ModelsWindow::new(window, cx))
    }) {
        Ok(_) => log::info!("models: the window opens"),
        Err(error) => log::error!("models: the window did not open: {error:#}"),
    }
}

/// The Local Models window's state.
pub struct ModelsWindow {
    loaded: Vec<Model>,
    installed: Vec<Model>,
    error: Option<String>,
    reading: Option<Task<()>>,
    _settings: Subscription,
}

impl ModelsWindow {
    fn new(win: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = cx.observe_global::<crate::settings::SettingsStore>(|_, cx| cx.notify());
        let mut window = Self {
            loaded: Vec::new(),
            installed: Vec::new(),
            error: None,
            reading: None,
            _settings: settings,
        };
        window.read(win, cx);
        window
    }

    /// Runs `ollama list` and `ollama ps` off the main thread, once each.
    fn read(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.error = None;
        let scan = cx.background_spawn(async move {
            let list = run("list");
            let ps = run("ps");
            (list, ps)
        });
        self.reading = Some(cx.spawn(async move |window, cx| {
            let (list, ps) = scan.await;
            window
                .update(cx, |window, cx| {
                    window.reading = None;
                    match (list, ps) {
                        (Ok(list), Ok(ps)) => {
                            window.installed = parse::rows(&list);
                            window.loaded = parse::rows(&ps);
                            log::info!(
                                "models: {} installed, {} loaded",
                                window.installed.len(),
                                window.loaded.len()
                            );
                        }
                        (Err(error), _) | (_, Err(error)) => {
                            window.error = Some(format!("ollama: {error}"));
                            log::error!("models: ollama did not run: {error}");
                        }
                    }
                    cx.notify();
                })
                .ok();
        }));
    }

    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.installed.clear();
        self.loaded.clear();
        self.read(window, cx);
    }

    /// The installed models not already loaded, so no name shows twice.
    fn rest(&self) -> Vec<Model> {
        parse::shown(&self.loaded, &self.installed)
    }
}

/// Runs one `ollama` command and returns its stdout, named on failure.
fn run(kind: &str) -> Result<String, String> {
    let output = std::process::Command::new("ollama")
        .args([kind])
        .output()
        .map_err(|error| format!("{kind}: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("{kind} failed")
        } else {
            stderr
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

impl Render for ModelsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        view::render(self, window, cx)
    }
}
