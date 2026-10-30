use ely_gpui_component::Assets;
use elyterminal::{
    agents, app,
    settings::SettingsStore,
    term::shell::{ShellIntegration, launch},
};
use gpui::App;

/// A Linux app with no display server fails at start instead of running headless.
#[cfg(target_os = "linux")]
fn application() -> gpui::Application {
    gpui_platform::linux(gpui::WindowingModes::WAYLAND | gpui::WindowingModes::X11)
}

#[cfg(not(target_os = "linux"))]
fn application() -> gpui::Application {
    gpui_platform::application()
}

fn run(cx: &mut App) -> anyhow::Result<()> {
    app::start(cx)?;
    let home = dirs::home_dir().ok_or_else(|| anyhow::anyhow!("app: no home folder"))?;
    let folder = SettingsStore::get(cx).kept_folder(&home);
    let launch = launch(
        &SettingsStore::get(cx).shell,
        folder,
        &cx.global::<ShellIntegration>().0,
    )?;
    app::open(launch, cx)?;
    cx.activate(true);
    Ok(())
}

fn main() {
    // An agent's hook answers before any window opens.
    if let Some(code) = agents::hook::run() {
        std::process::exit(code);
    }
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("elyterminal=info"))
        .init();
    application().with_assets(Assets).run(|cx: &mut App| {
        ely_gpui_component::init(cx).expect("Ely failed to start");
        if let Err(error) = run(cx) {
            log::error!("{error:#}");
            std::process::exit(1);
        }
    });
}
