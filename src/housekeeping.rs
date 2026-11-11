//! The Background window: what is left running, read from `ps`, grouped by what it does.

use ely_gpui_component::{
    forms::{InputEvent, TextInput},
    theme::ActiveTheme,
};
use gpui::{
    App, AppContext, Bounds, Context, Entity, Render, Subscription, Task, TitlebarOptions, Window,
    WindowBounds, WindowDecorations, WindowOptions, actions, px, size,
};

use crate::app::APP_ID;

pub mod probe;
#[cfg(test)]
mod tests;
mod view;

use probe::{Process, args, grouped, parse};

actions!(terminai, [OpenHousekeeping]);

/// Registers the Background action; the View menu opens it.
pub fn init(cx: &mut App) {
    cx.on_action(|_: &OpenHousekeeping, cx| open_window(cx));
}

/// Opens the Background window, or brings the open one forward.
fn open_window(cx: &mut App) {
    let open = cx
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<HousekeepingWindow>());
    if let Some(window) = open {
        log::info!("housekeeping: the window comes forward");
        if let Err(error) = window.update(cx, |_, window, _| window.activate_window()) {
            log::error!("housekeeping: the window did not come forward: {error:#}");
        }
        return;
    }
    let bounds = Bounds::centered(None, size(px(920.0), px(640.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("Background".into()),
            appears_transparent: true,
            traffic_light_position: Some(cx.theme().traffic_light_origin()),
        }),
        window_decorations: Some(WindowDecorations::Client),
        ..Default::default()
    };
    match cx.open_window(options, |window, cx| {
        window.set_app_id(APP_ID);
        cx.new(|cx| HousekeepingWindow::new(window, cx))
    }) {
        Ok(_) => log::info!("housekeeping: the window opens"),
        Err(error) => log::error!("housekeeping: the window did not open: {error:#}"),
    }
}

/// The Background window's state.
pub struct HousekeepingWindow {
    processes: Vec<Process>,
    query: Entity<TextInput>,
    text: String,
    reading: Option<Task<()>>,
    error: Option<String>,
    _typed: Subscription,
}

impl HousekeepingWindow {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = cx.new(|cx| TextInput::new(window, cx).placeholder("Search processes"));
        let typed = cx.subscribe(&query, |this, input, event: &InputEvent, cx| {
            if let InputEvent::Changed = event {
                this.text = input.read(cx).text().to_string();
                cx.notify();
            }
        });
        let mut window = Self {
            processes: Vec::new(),
            query,
            text: String::new(),
            reading: None,
            error: None,
            _typed: typed,
        };
        window.read(cx);
        window
    }

    /// Reads `ps` off the main thread; a failure says so rather than showing an empty list.
    fn read(&mut self, cx: &mut Context<Self>) {
        let read =
            cx.background_spawn(
                async move { std::process::Command::new("ps").args(args()).output() },
            );
        self.error = None;
        self.reading = Some(cx.spawn(async move |window, cx| {
            let result = read.await;
            window
                .update(cx, |window, cx| {
                    window.reading = None;
                    match result {
                        Ok(output) if output.status.success() => {
                            window.processes = parse(&String::from_utf8_lossy(&output.stdout));
                            log::info!("housekeeping: {} processes read", window.processes.len());
                        }
                        Ok(output) => {
                            window.error = Some(format!(
                                "ps failed: {}",
                                String::from_utf8_lossy(&output.stderr).trim()
                            ));
                            log::error!("housekeeping: ps failed");
                        }
                        Err(error) => {
                            window.error = Some(format!("ps did not run: {error}"));
                            log::error!("housekeeping: ps did not run: {error}");
                        }
                    }
                    cx.notify();
                })
                .ok();
        }));
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.processes.clear();
        self.read(cx);
    }

    /// The processes the search leaves, still grouped.
    fn groups(&self) -> Vec<(probe::Kind, Vec<Process>)> {
        let needle = self.text.trim().to_lowercase();
        let shown: Vec<Process> = self
            .processes
            .iter()
            .filter(|process| needle.is_empty() || process.command.to_lowercase().contains(&needle))
            .cloned()
            .collect();
        grouped(&shown)
    }
}

impl Render for HousekeepingWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        view::render(self, cx)
    }
}
