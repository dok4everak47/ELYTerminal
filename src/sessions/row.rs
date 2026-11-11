//! A session's row: its name, folder and doings, the chip hover shows, and the menu both open.

use std::{
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use ely_gpui_component::{
    buttons::{ButtonVariant, IconButton},
    forms::TextInput,
    primitives::{Icon, IconName},
    theme::{ActiveTheme, ControlSize, IconSize, Radius, TextSize},
};
use gpui::{
    AnyElement, App, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Subscription, div, prelude::*, px, relative,
};

use super::{Look, Session, plain, shown, status, title};
use crate::workspace::Workspace;

/// How long the working bar's light takes to cross its row.
const CROSSING: f32 = 1.6;

mod lines;
mod menu;

pub use menu::menu;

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
    /// Whether the row stands under a group header, which carries the ahead/behind count.
    pub grouped: bool,
    /// Whether it edits a file another session of its work tree edits too.
    pub clash: bool,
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
        grouped,
        clash,
        editor,
    } = spec;
    let terminal = session.terminal.read(cx);
    let look = session
        .look
        .map(|(look, since)| (look, now.saturating_duration_since(since)));
    let record = terminal.records().shown().map(|(_, record)| record);
    let action = record.and_then(|record| record.msg.as_deref()).map(plain);
    let clock = look.map(|(_, elapsed)| title::elapsed(elapsed));
    let path = shown(&session.folder, home);
    let theme = cx.theme();
    let (ahead, behind) = match (grouped, session.summary.as_ref()) {
        (false, Some(summary)) => (summary.ahead, summary.behind),
        _ => (0, 0),
    };
    let facts = lines::Facts {
        path: &path,
        title: session.display_title(cx),
        branch: session
            .summary
            .as_ref()
            .map(|summary| summary.branch.as_str()),
        ahead,
        behind,
        added: session.summary.as_ref().map_or(0, |summary| summary.added),
        removed: session
            .summary
            .as_ref()
            .map_or(0, |summary| summary.removed),
        clock: clock.as_deref(),
        action: action.as_deref(),
        agent: status::agent(session, cx).map(|agent| agent.name()),
        shortcut: shortcut(index, count).is_some(),
        strong: session.bell || session.waiting,
    };
    let group = SharedString::from(format!("session-row-{pid}"));
    let mut lead = match session.critter(now, cx) {
        Some((agent, mood, elapsed)) => Some(status::tipped(
            session,
            super::sprite::avatar(agent, mood, elapsed, cx),
            cx,
        )),
        None => status::mark(session, now, cx).or_else(|| {
            let elapsed = now.saturating_duration_since(session.opened);
            Some(status::tipped(
                session,
                super::sprite::default_avatar(elapsed, cx),
                cx,
            ))
        }),
    };
    let bell = session
        .bell
        .then(|| Icon::new(IconName::Bell).color(cx.theme().colors.warning));
    let pin = session
        .pinned
        .then(|| Icon::new(IconName::Pin).color(cx.theme().colors.fg_muted));
    let unseen = session
        .unseen
        .then(|| unseen(session.unseen_lit(now, reduced(cx)), cx));
    let clash = clash.then(|| {
        Icon::new(IconName::File)
            .size(IconSize::Xs)
            .color(cx.theme().colors.warning)
    });
    if lead.is_some() || pin.is_some() || bell.is_some() || unseen.is_some() || clash.is_some() {
        lead = Some(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap_1()
                .children(lead)
                .children(pin)
                .children(clash)
                .children(bell)
                .children(unseen)
                .into_any_element(),
        );
    }
    let card = div()
        .id(("session-card", pid))
        .relative()
        .flex()
        .items_center()
        .gap_2()
        .min_w_0()
        .flex_1()
        .px_1p5()
        .py_4()
        .rounded(theme.radius(Radius::Lg))
        .when(active, |card| {
            card.bg(theme.colors.hover)
                .border_1()
                .border_color(theme.colors.accent.opacity(0.35))
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .top_2()
                        .bottom_2()
                        .w(px(3.))
                        .rounded_full()
                        .bg(theme.colors.accent),
                )
        })
        .when(!active && session.hovered, |card| {
            card.bg(theme.colors.hover.opacity(0.6))
        })
        .on_click({
            let workspace = workspace.clone();
            move |_, window, cx| workspace.update(cx, |this, cx| this.select(index, window, cx))
        })
        .children(lead)
        .child(if condensed {
            lines::condensed(facts, cx)
        } else {
            lines::body(facts, cx)
        })
        .child(trailing(index, count, &group, cx));
    let mut body = div().flex_1().min_w_0().flex_col().child(card);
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
    let over = workspace.clone();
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
        .relative()
        .flex()
        .items_stretch()
        .children(accent)
        .child(body)
        .children(hover_chip(workspace, session, editor, cx))
        .on_mouse_down(gpui::MouseButton::Right, move |event, _, cx| {
            this.update(cx, |this, cx| this.open_menu(pid, event.position, cx))
        })
        .on_hover(move |hovered, _, cx| over.update(cx, |this, cx| this.pointed(pid, *hovered, cx)))
        .into_any_element()
}

/// The session's row while it is renamed: a field where its title stood.
fn renaming_row(workspace: &Entity<Workspace>, renaming: &Renaming) -> AnyElement {
    let this = workspace.clone();
    let press = workspace.clone();
    let pid = renaming.pid;
    div()
        .id(("session-rename", pid))
        .px_3()
        .py_4()
        .on_key_down(move |event, window, cx| {
            if event.keystroke.key == "escape" {
                cx.stop_propagation();
                this.update(cx, |this, cx| this.finish_rename(false, true, window, cx));
            }
        })
        .on_mouse_down(gpui::MouseButton::Right, move |event, _, cx| {
            press.update(cx, |this, cx| this.open_menu(pid, event.position, cx))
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

/// The row's trailing: the shortcut badge, hidden under the pointer so the chip may cover it.
fn trailing(index: usize, count: usize, group: &SharedString, cx: &App) -> AnyElement {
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
    div()
        .absolute()
        .top_4()
        .right_2()
        .children(badge)
        .into_any_element()
}

/// The hover chip: the editor, more and close buttons, drawn only under the pointer, so it never takes a Tab stop.
/// Spans the whole row from the right, covering the shortcut badge, centred on the row.
fn hover_chip(
    workspace: &Entity<Workspace>,
    session: &Session,
    editor: Option<&str>,
    cx: &App,
) -> Option<AnyElement> {
    if !session.hovered {
        return None;
    }
    let pid = session.terminal.read(cx).pid() as usize;
    let theme = cx.theme();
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
    Some(
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .right_0()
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
                        shut.update(cx, |this, cx| this.close_pid(pid, window, cx));
                    }),
            )
            .into_any_element(),
    )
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
        Ok(mut child) => {
            log::info!(
                "app: {} opens in {program}, process {}",
                folder.display(),
                child.id()
            );
            // Waited for on a thread of its own, so a closed editor leaves no zombie.
            thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(error) => log::error!("app: {program} did not open {}: {error}", folder.display()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
