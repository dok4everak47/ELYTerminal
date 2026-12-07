//! The menu a row opens: renaming it, ordering it, its colour, and closing it or its neighbours.

use ely_gpui_component::{
    menus::{Menu, MenuItem},
    primitives::IconName,
};
use gpui::{App, Entity, Window};

use super::Session;
use crate::{sessions::Accent, workspace::Workspace};

/// The menu a row opens: renaming it, ordering it, its colour, and closing it or its neighbours.
pub fn menu(
    workspace: &Entity<Workspace>,
    pid: usize,
    session: &Session,
    count: usize,
    up: bool,
    down: bool,
    herdr: bool,
) -> Menu {
    let rename = workspace.clone();
    let upwards = workspace.clone();
    let downwards = workspace.clone();
    let others = workspace.clone();
    let close = workspace.clone();
    let pinner = workspace.clone();
    let here = workspace.clone();
    let folder = session.folder.clone();
    let with = workspace.clone();
    let with_folder = session.folder.clone();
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
    let pinned = session.pinned;
    let follower = workspace.clone();
    let peeker = workspace.clone();
    let parker = workspace.clone();
    let mut menu = Menu::new().item(
        MenuItem::new("New Session Here")
            .icon(IconName::Plus)
            .on_click(move |window, cx| {
                let folder = folder.clone();
                here.update(cx, |this, cx| this.new_session_here(folder, window, cx));
            }),
    );
    let agents = crate::launcher::installed();
    if !agents.is_empty() {
        let mut open_with = Menu::new();
        for &(name, program) in agents {
            let this = with.clone();
            let folder = with_folder.clone();
            open_with = open_with.item(MenuItem::new(name).on_click(move |window, cx| {
                this.update(cx, |this, cx| {
                    this.open_agent(folder.clone(), program, window, cx)
                });
            }));
        }
        menu = menu.item(MenuItem::submenu("Open With", open_with).icon(IconName::Bot));
    }
    if herdr {
        let follower = follower.clone();
        menu = menu.item(
            MenuItem::new("Show in herdr")
                .icon(IconName::ExternalLink)
                .on_click(move |_, cx| {
                    follower.update(cx, |this, cx| this.focus_herdr(pid, cx));
                }),
        );
    }
    menu = menu.item(
        MenuItem::new("Park")
            .icon(IconName::Archive)
            .on_click(move |window, cx| {
                parker.update(cx, |this, cx| this.park(pid, window, cx));
            }),
    );
    menu = menu.item(
        MenuItem::new("Peek")
            .icon(IconName::Eye)
            .on_click(move |window, cx| {
                peeker.update(cx, |this, cx| this.peek(pid, window, cx));
            }),
    );
    menu.separator()
        .item(
            MenuItem::new(if pinned { "Unpin" } else { "Pin" })
                .icon(if pinned {
                    IconName::PinOff
                } else {
                    IconName::Pin
                })
                .on_click(move |window, cx| {
                    pinner.update(cx, |this, cx| this.pin(pid, !pinned, window, cx));
                }),
        )
        .separator()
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
                .disabled(!up)
                .on_click(move |window, cx| {
                    upwards.update(cx, |this, cx| this.move_session(pid, -1, window, cx));
                }),
        )
        .item(
            MenuItem::new("Move Down")
                .icon(IconName::ArrowDown)
                .disabled(!down)
                .on_click(move |window, cx| {
                    downwards.update(cx, |this, cx| this.move_session(pid, 1, window, cx));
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
) -> impl Fn(&mut Window, &mut App) + 'static {
    let this = workspace.clone();
    move |_, cx| this.update(cx, |this, cx| this.wear(pid, accent, cx))
}
