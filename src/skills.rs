//! The Skills window: every skill installed for the agents, read from their folders.

use std::path::PathBuf;

use ely_gpui_component::forms::{InputEvent, TextInput};
use ely_gpui_component::theme::ActiveTheme;
use gpui::{
    App, AppContext, Bounds, Context, Entity, Render, Subscription, Task, TitlebarOptions, Window,
    WindowBounds, WindowDecorations, WindowOptions, actions, px, size,
};

use crate::{app::APP_ID, settings::SettingsStore};

pub mod scan;
#[cfg(test)]
mod tests;
mod view;

use scan::{Group, HOME_GROUPS, PROJECT_GROUPS, Skill, collect, scan, search};

actions!(terminai, [OpenSkills]);

/// Registers the Skills action; the View menu opens it.
pub fn init(cx: &mut App) {
    cx.on_action(|_: &OpenSkills, cx| open_window(cx));
}

/// Opens the Skills window, or brings the open one forward.
fn open_window(cx: &mut App) {
    let open = cx
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<SkillsWindow>());
    if let Some(window) = open {
        log::info!("skills: the window comes forward");
        if let Err(error) = window.update(cx, |_, window, _| window.activate_window()) {
            log::error!("skills: the window did not come forward: {error:#}");
        }
        return;
    }
    let bounds = Bounds::centered(None, size(px(900.0), px(620.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("Skills".into()),
            appears_transparent: true,
            traffic_light_position: Some(cx.theme().traffic_light_origin()),
        }),
        window_decorations: Some(WindowDecorations::Client),
        ..Default::default()
    };
    match cx.open_window(options, |window, cx| {
        window.set_app_id(APP_ID);
        cx.new(|cx| SkillsWindow::new(window, cx))
    }) {
        Ok(_) => log::info!("skills: the window opens"),
        Err(error) => log::error!("skills: the window did not open: {error:#}"),
    }
}

/// The Skills window's state.
pub struct SkillsWindow {
    skills: Vec<Skill>,
    query: Entity<TextInput>,
    text: String,
    reading: Option<Task<()>>,
    project: Option<PathBuf>,
    _typed: Subscription,
}

impl SkillsWindow {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = cx.new(|cx| TextInput::new(window, cx).placeholder("Search skills"));
        let typed = cx.subscribe(&query, |this, input, event: &InputEvent, cx| {
            if let InputEvent::Changed = event {
                this.text = input.read(cx).text().to_string();
                cx.notify();
            }
        });
        let mut window = Self {
            skills: Vec::new(),
            query,
            text: String::new(),
            reading: None,
            project: None,
            _typed: typed,
        };
        window.read(cx);
        window
    }

    /// Reads the home and project folders off the main thread.
    fn read(&mut self, cx: &mut Context<Self>) {
        let home = dirs::home_dir();
        let project = Some(SettingsStore::get(cx).last_folder.clone())
            .filter(|folder| !folder.is_empty())
            .map(PathBuf::from);
        self.project = project.clone();
        let found = cx.background_spawn(async move { gather(home.as_deref(), project.as_deref()) });
        self.reading = Some(cx.spawn(async move |window, cx| {
            let skills = found.await;
            window
                .update(cx, |window, cx| {
                    window.reading = None;
                    window.skills = skills;
                    cx.notify();
                })
                .ok();
        }));
    }

    /// Reads again; the Refresh button asks.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.skills.clear();
        self.read(cx);
    }

    /// The skills the search leaves, for the view.
    fn shown(&self) -> Vec<Skill> {
        search(&self.skills, &self.text)
    }
}

impl Render for SkillsWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        view::render(self, cx)
    }
}

/// All the skills under the home and project folders; nothing is run or fetched.
fn gather(home: Option<&std::path::Path>, project: Option<&std::path::Path>) -> Vec<Skill> {
    let mut skills = Vec::new();
    let Some(home) = home else { return skills };
    for &(folder, group) in HOME_GROUPS {
        for found in scan(&home.join(folder), group) {
            collect(&mut skills, found);
        }
    }
    if let Some(project) = project {
        for &(folder, group) in PROJECT_GROUPS {
            for found in scan(&project.join(folder), group) {
                collect(&mut skills, found);
            }
        }
    }
    skills
}

/// Whether a group has any skills, for the view's headings.
pub fn grouped(skills: &[Skill]) -> Vec<(Group, Vec<Skill>)> {
    let mut out: Vec<(Group, Vec<Skill>)> = Vec::new();
    for skill in skills {
        if let Some((_, rows)) = out.iter_mut().find(|(group, _)| *group == skill.group) {
            rows.push(skill.clone());
        } else {
            out.push((skill.group, vec![skill.clone()]));
        }
    }
    out.sort_by_key(|(group, _)| group.rank());
    out
}
