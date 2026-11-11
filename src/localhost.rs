//! The Localhost window: what is listening, grouped by the project it runs in.

use ely_gpui_component::theme::ActiveTheme;
use gpui::{
    App, AppContext, Bounds, Context, Render, Subscription, Task, TitlebarOptions, Window,
    WindowBounds, WindowDecorations, WindowOptions, actions, px, size,
};

use crate::app::APP_ID;

pub mod scan;
#[cfg(test)]
mod tests;
mod view;

use scan::{Project, Server};

actions!(terminai, [OpenLocalhost]);

/// Registers the Localhost action; the View menu opens it.
pub fn init(cx: &mut App) {
    cx.on_action(|_: &OpenLocalhost, cx| open_window(cx));
}

/// Opens the Localhost window, or brings the open one forward.
fn open_window(cx: &mut App) {
    let open = cx
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<LocalhostWindow>());
    if let Some(window) = open {
        log::info!("localhost: the window comes forward");
        if let Err(error) = window.update(cx, |_, window, _| window.activate_window()) {
            log::error!("localhost: the window did not come forward: {error:#}");
        }
        return;
    }
    let bounds = Bounds::centered(None, size(px(880.0), px(600.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("Localhost".into()),
            appears_transparent: true,
            traffic_light_position: Some(cx.theme().traffic_light_origin()),
        }),
        window_decorations: Some(WindowDecorations::Client),
        ..Default::default()
    };
    match cx.open_window(options, |window, cx| {
        window.set_app_id(APP_ID);
        cx.new(|cx| LocalhostWindow::new(window, cx))
    }) {
        Ok(_) => log::info!("localhost: the window opens"),
        Err(error) => log::error!("localhost: the window did not open: {error:#}"),
    }
}

/// The Localhost window's state.
pub struct LocalhostWindow {
    servers: Vec<Server>,
    error: Option<String>,
    reading: Option<Task<()>>,
    _settings: Subscription,
}

impl LocalhostWindow {
    fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = cx.observe_global::<crate::settings::SettingsStore>(|_, cx| cx.notify());
        let mut window = Self {
            servers: Vec::new(),
            error: None,
            reading: None,
            _settings: settings,
        };
        window.read(cx);
        window
    }

    /// Reads the listening table and every process's folder off the main thread, two `lsof` calls.
    fn read(&mut self, cx: &mut Context<Self>) {
        self.error = None;
        log::info!("localhost: scanning");
        let scan = cx.background_spawn(async move { gather() });
        self.reading = Some(cx.spawn(async move |window, cx| {
            let result = scan.await;
            window
                .update(cx, |window, cx| {
                    window.reading = None;
                    match result {
                        Ok(found) => {
                            window.error = None;
                            if window.servers != found {
                                log::info!("localhost: {} servers", found.len());
                                window.servers = found;
                            }
                        }
                        Err(error) => {
                            log::error!("localhost: {error}");
                            window.error = Some(error);
                        }
                    }
                    cx.notify();
                })
                .ok();
        }));
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.servers.clear();
        self.read(cx);
    }

    /// The servers grouped by the folder they run in.
    fn projects(&self) -> Vec<Project> {
        scan::projects(&self.servers)
    }
}

/// Runs both `lsof` calls, the listening table first, then every folder in one.
fn gather() -> Result<Vec<Server>, String> {
    let listening = run(&["-nP", "-iTCP", "-sTCP:LISTEN", "+c0"])
        .map_err(|error| format!("lsof failed: {error}"))?;
    let entries = crate::ports::parse::parse(&listening);
    if entries.is_empty() {
        return Ok(Vec::new());
    }
    let mut pids: Vec<String> = entries.iter().map(|entry| entry.pid.to_string()).collect();
    pids.sort();
    pids.dedup();
    let list = pids.join(",");
    let folders = run(&["-a", "-d", "cwd", "-Fn", "-p", &list])
        .map_err(|error| format!("lsof failed naming the folders: {error}"))?;
    let cwds = scan::cwds(&folders);
    Ok(scan::servers(&entries, &cwds))
}

/// Runs one `lsof` command and returns its stdout; a failed status names what it said.
fn run(args: &[&str]) -> Result<String, String> {
    let output = std::process::Command::new("lsof")
        .args(args)
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "lsof found nothing".to_string()
        } else {
            stderr
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

impl Render for LocalhostWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        view::render(self, cx)
    }
}
