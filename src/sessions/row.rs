//! A session's row: its name, folder and doings, the chip hover shows, and the menu both open.

use std::{
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use ely_gpui_component::{
    buttons::{ButtonVariant, IconButton},
    forms::TextInput,
    lists::ListItem,
    menus::{Menu, MenuItem},
    primitives::{Icon, IconName},
    theme::{ActiveTheme, ControlSize, Radius, TextSize},
};
use gpui::{
    AnyElement, App, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, Styled, Subscription, div, prelude::*, px, relative,
};

use super::{Accent, Look, Session, plain, shown, status, title};
use crate::{git, term::Agent, workspace::Workspace};

/// How long the working bar's light takes to cross its row.
const CROSSING: f32 = 1.6;

/// A session being renamed: its terminal, its field, and what tells the workspace of Enter and of leaving.
pub struct Renaming {
    pub pid: usize,
    pub field: Entity<TextInput>,
    pub _events: Subscription,
}

/// What a row shows, and where.
pub struct Spec<'a> {
    pub workspace: &'a Entity<Workspace>,
    pub index: usize,
    pub count: usize,
    pub session: &'a Session,
    pub active: bool,
    pub home: Option<&'a Path>,
    pub now: Instant,
    pub condensed: bool,
    /// The program that opens a folder, when the settings name one.
    pub editor: Option<&'a str>,
}

/// The row of session `spec.index`: its title, folder and doings, the mark of its status, its shortcuts, and what hover and a right press offer.
pub fn row(spec: Spec<'_>, renaming: Option<&Renaming>, cx: &App) -> AnyElement {
    let pid = spec.session.terminal.read(cx).pid() as usize;
    if let Some(renaming) = renaming.filter(|renaming| renaming.pid == pid) {
        return renaming_row(spec.workspace, renaming);
    }
    let Spec {
        workspace,
        index,
        count,
        session,
        active,
        home,
        now,
        condensed,
        editor,
    } = spec;
    let terminal = session.terminal.read(cx);
    let look = session
        .look
        .map(|(look, since)| (look, now.saturating_duration_since(since)));
    let record = terminal.records().shown().map(|(_, record)| record);
    let action = record.and_then(|record| record.msg.as_deref()).map(plain);
    let clock = look
        .filter(|(look, _)| matches!(look, Look::Working(_) | Look::Waiting | Look::Error))
        .map(|(_, elapsed)| title::elapsed(elapsed));
    let mut item = ListItem::new(("session", pid), session.display_title().to_string())
        .selected(active)
        .strong(session.bell || session.waiting)
        .on_click({
            let workspace = workspace.clone();
            move |_, window, cx| workspace.update(cx, |this, cx| this.select(index, window, cx))
        });
    if !condensed {
        item = item.description(shown(&session.folder, home));
    }
    if let Some(facts) = facts(
        status::agent(session, cx),
        session.summary.as_ref(),
        clock,
        action.as_deref(),
    ) {
        item = item.detail(facts);
    }
    let group = SharedString::from(format!("session-row-{pid}"));
    let lead = match session.critter(now, cx) {
        Some((agent, mood, elapsed)) => Some(status::tipped(
            session,
            super::sprite::avatar(agent, mood, elapsed, cx),
            cx,
        )),
        None => status::mark(session, now, cx),
    };
    let bell = session
        .bell
        .then(|| Icon::new(IconName::Bell).color(cx.theme().colors.warning));
    let unseen = session
        .unseen
        .then(|| unseen(session.unseen_lit(now, reduced(cx)), cx));
    if lead.is_some() || bell.is_some() || unseen.is_some() {
        item = item.leading(
            div()
                .flex()
                .items_center()
                .gap_1()
                .children(lead)
                .children(bell)
                .children(unseen),
        );
    }
    item = item.trailing(trailing(
        workspace, index, count, session, editor, &group, cx,
    ));
    let mut body = div().flex_1().min_w_0().flex_col().child(item);
    if !condensed && let Some(bar) = activity(look, reduced(cx), cx) {
        body = body.child(bar);
    }
    body = body.children(super::pending::prompt(
        workspace,
        index,
        &session.terminal,
        cx,
    ));
    let this = workspace.clone();
    let accent = session.accent.map(|accent| {
        div()
            .flex_none()
            .w(px(2.))
            .my_1()
            .rounded_full()
            .bg(accent.color(cx))
    });
    div()
        .id(("session-row", pid))
        .group(group)
        .flex()
        .items_stretch()
        .children(accent)
        .child(body)
        .on_mouse_down(gpui::MouseButton::Right, move |event, _, cx| {
            this.update(cx, |this, cx| this.open_menu(pid, event.position, cx))
        })
        .into_any_element()
}

/// The session's row while it is renamed: a field where its title stood.
fn renaming_row(workspace: &Entity<Workspace>, renaming: &Renaming) -> AnyElement {
    let this = workspace.clone();
    div()
        .id(("session-rename", renaming.pid))
        .px_3()
        .py_1p5()
        .on_key_down(move |event, window, cx| {
            if event.keystroke.key == "escape" {
                cx.stop_propagation();
                this.update(cx, |this, cx| this.finish_rename(false, true, window, cx));
            }
        })
        .child(renaming.field.clone())
        .into_any_element()
}

/// The unseen dot, lit or dark on its blink.
fn unseen(lit: bool, cx: &App) -> AnyElement {
    div()
        .flex_none()
        .size(px(6.))
        .rounded_full()
        .bg(cx.theme().colors.success)
        .when(!lit, |dot| dot.opacity(0.))
        .into_any_element()
}

/// What the row's detail line says: how long its state has lasted, the last tool, the agent, the branch and its counts.
pub fn facts(
    agent: Option<Agent>,
    summary: Option<&git::Summary>,
    clock: Option<String>,
    action: Option<&str>,
) -> Option<String> {
    let git = summary.map(|summary| match (summary.added, summary.removed) {
        (0, 0) => summary.branch.clone(),
        (added, removed) => format!("{} · +{added} -{removed}", summary.branch),
    });
    let named = agent.map(|agent| agent.name().to_string());
    let action = action.map(str::to_string);
    let facts: Vec<String> = clock
        .into_iter()
        .chain(action)
        .chain(named)
        .chain(git)
        .collect();
    (!facts.is_empty()).then(|| facts.join(" · "))
}

/// The row's trailing: its shortcut, which hover swaps for the chip of what it offers.
fn trailing(
    workspace: &Entity<Workspace>,
    index: usize,
    count: usize,
    session: &Session,
    editor: Option<&str>,
    group: &SharedString,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let pid = session.terminal.read(cx).pid() as usize;
    let place = shortcut(index, count);
    let badge = place.map(|place| {
        let theme = cx.theme();
        let place = SharedString::from(place);
        div()
            .flex_none()
            .px_1p5()
            .py_0p5()
            .rounded_full()
            .bg(theme.colors.hover)
            .text_size(theme.text_size(TextSize::Xs))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.colors.fg_muted)
            .group_hover(group.clone(), |style| style.opacity(0.))
            .child(place)
    });
    let more = workspace.clone();
    let shut = workspace.clone();
    let editor = editor.map(|program| {
        let (program, folder) = (program.to_string(), session.folder.clone());
        IconButton::new(("open-editor", pid), IconName::Code)
            .variant(ButtonVariant::Ghost)
            .size(ControlSize::Sm)
            .tooltip("Open in editor")
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                open_editor(&program, &folder);
            })
    });
    let chip = div()
        .absolute()
        .top_0()
        .right_0()
        .opacity(0.)
        .group_hover(group.clone(), |style| style.opacity(1.))
        .flex()
        .items_center()
        .gap_1()
        .p_0p5()
        .rounded(theme.radius(Radius::Sm))
        .bg(theme.colors.overlay)
        .border_1()
        .border_color(theme.colors.border_strong)
        .children(editor)
        .child(
            IconButton::new(("more-session", pid), IconName::Ellipsis)
                .variant(ButtonVariant::Ghost)
                .size(ControlSize::Sm)
                .tooltip("More")
                .on_click(move |event, _, cx| {
                    cx.stop_propagation();
                    let at = event.position();
                    more.update(cx, |this, cx| this.open_menu(pid, at, cx));
                }),
        )
        .child(
            IconButton::new(("close-session", pid), IconName::X)
                .variant(ButtonVariant::Ghost)
                .size(ControlSize::Sm)
                .tooltip("Close session")
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    shut.update(cx, |this, cx| this.close(index, window, cx));
                }),
        );
    div()
        .relative()
        .flex()
        .items_center()
        .children(badge)
        .child(chip)
        .into_any_element()
}

/// The shortcut Cmd-N (Alt-N off macOS) names session `index` of `count` by, if a key names it.
pub fn shortcut(index: usize, count: usize) -> Option<String> {
    let place = index + 1;
    let mark = if cfg!(target_os = "macos") {
        "⌘"
    } else {
        "⌥"
    };
    if place <= 8 || place == count && place <= 9 {
        Some(format!("{mark}{place}"))
    } else if place == count {
        Some(format!("{mark}9"))
    } else {
        None
    }
}

/// The bar under a working or waiting row: a light crossing while it works, a warning line while it waits.
fn activity(look: Option<(Look, Duration)>, reduced: bool, cx: &App) -> Option<AnyElement> {
    let (look, elapsed) = look?;
    let color = match look {
        Look::Working(_) => cx.theme().colors.info,
        Look::Waiting => cx.theme().colors.warning,
        _ => return None,
    };
    let moving = matches!(look, Look::Working(_)) && !reduced;
    let track = div()
        .relative()
        .h(px(2.))
        .mx_3()
        .mt_1()
        .rounded_full()
        .overflow_hidden()
        .bg(color.opacity(0.25));
    let light = if moving {
        let phase = (elapsed.as_secs_f32() / CROSSING).fract();
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .w(relative(0.3))
            .left(relative(phase * 0.7))
            .bg(color)
    } else {
        div().size_full().bg(color)
    };
    Some(track.child(light).into_any_element())
}

/// Whether the system asks for less motion.
fn reduced(cx: &App) -> bool {
    cx.reduce_motion() || cx.theme().reduced_motion
}

/// Opens `folder` in the editor `program` the settings name.
fn open_editor(program: &str, folder: &Path) {
    let opened = Command::new(program)
        .arg(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    match opened {
        Ok(child) => log::info!(
            "app: {} opens in {program}, process {}",
            folder.display(),
            child.id()
        ),
        Err(error) => log::error!("app: {program} did not open {}: {error}", folder.display()),
    }
}

/// The menu a row opens: renaming it, ordering it, its colour, and closing it or its neighbours.
pub fn menu(
    workspace: &Entity<Workspace>,
    pid: usize,
    index: usize,
    session: &Session,
    count: usize,
) -> Menu {
    let rename = workspace.clone();
    let up = workspace.clone();
    let down = workspace.clone();
    let others = workspace.clone();
    let close = workspace.clone();
    let mut colors = Menu::new().item(
        MenuItem::radio("None", session.accent.is_none()).on_click(wearing(workspace, pid, None)),
    );
    for accent in Accent::ALL {
        colors = colors.item(
            MenuItem::radio(accent.name(), session.accent == Some(accent)).on_click(wearing(
                workspace,
                pid,
                Some(accent),
            )),
        );
    }
    Menu::new()
        .item(
            MenuItem::new("Rename…")
                .icon(IconName::Pencil)
                .on_click(move |window, cx| {
                    rename.update(cx, |this, cx| this.begin_rename(pid, window, cx));
                }),
        )
        .separator()
        .item(
            MenuItem::new("Move Up")
                .icon(IconName::ArrowUp)
                .disabled(index == 0)
                .on_click(move |window, cx| {
                    up.update(cx, |this, cx| this.move_session(pid, -1, window, cx));
                }),
        )
        .item(
            MenuItem::new("Move Down")
                .icon(IconName::ArrowDown)
                .disabled(index + 1 >= count)
                .on_click(move |window, cx| {
                    down.update(cx, |this, cx| this.move_session(pid, 1, window, cx));
                }),
        )
        .item(MenuItem::submenu("Tab Color", colors).icon(IconName::Palette))
        .separator()
        .item(
            MenuItem::new("Close Others")
                .icon(IconName::X)
                .disabled(count <= 1)
                .on_click(move |window, cx| {
                    others.update(cx, |this, cx| this.close_others(pid, window, cx));
                }),
        )
        .item(
            MenuItem::new("Close Session")
                .icon(IconName::X)
                .on_click(move |window, cx| {
                    close.update(cx, |this, cx| this.close_pid(pid, window, cx));
                }),
        )
}

/// What a colour row does: wears it on session `pid`, or takes its colour away.
fn wearing(
    workspace: &Entity<Workspace>,
    pid: usize,
    accent: Option<Accent>,
) -> impl Fn(&mut gpui::Window, &mut App) + 'static {
    let this = workspace.clone();
    move |_, cx| this.update(cx, |this, cx| this.wear(pid, accent, cx))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_detail_line_leads_with_what_is_happening_now() {
        let summary = |added, removed| git::Summary {
            root: std::path::PathBuf::from("/repo"),
            branch: "main".into(),
            added,
            removed,
        };
        assert_eq!(facts(None, None, None, None), None);
        assert_eq!(
            facts(Some(Agent::Claude), None, None, None).as_deref(),
            Some("Claude")
        );
        assert_eq!(
            facts(None, Some(&summary(2, 1)), None, None).as_deref(),
            Some("main · +2 -1")
        );
        assert_eq!(
            facts(
                Some(Agent::Claude),
                Some(&summary(0, 0)),
                Some("2m".into()),
                Some("Edit: cart.py")
            )
            .as_deref(),
            Some("2m · Edit: cart.py · Claude · main")
        );
        assert_eq!(
            facts(None, Some(&summary(0, 3)), None, Some("Run: make")).as_deref(),
            Some("Run: make · main · +0 -3")
        );
    }

    #[test]
    fn the_shortcut_badge_names_the_keys_that_reach_the_session() {
        let mark = if cfg!(target_os = "macos") {
            "⌘"
        } else {
            "⌥"
        };
        let shown = |index, count| shortcut(index, count).unwrap_or_default();
        assert_eq!(shown(0, 3), format!("{mark}1"));
        assert_eq!(shown(7, 9), format!("{mark}8"));
        assert_eq!(shown(8, 9), format!("{mark}9"));
        assert_eq!(shown(8, 10), "", "the ninth is no last");
        assert_eq!(shown(9, 10), format!("{mark}9"), "the last");
        assert_eq!(shown(10, 12), "");
    }
}
