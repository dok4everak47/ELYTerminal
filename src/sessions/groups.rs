use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use ely_gpui_component::{
    primitives::{Icon, IconName},
    theme::{ActiveTheme, IconSize, Radius, TextSize},
};
use gpui::{
    AnyElement, App, Entity, FontWeight, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, prelude::*, px,
};

use super::{Look, Session, one_line};
use crate::workspace::Workspace;

/// What a group is made of: the work tree a session stands in, and the branch it is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key<'a> {
    pub root: &'a Path,
    pub branch: Option<&'a str>,
}

impl<'a> From<&'a Session> for Key<'a> {
    fn from(session: &'a Session) -> Self {
        Key {
            root: session.worktree(),
            branch: session
                .summary
                .as_ref()
                .map(|summary| summary.branch.as_str()),
        }
    }
}

/// A work tree's sessions, as the column groups them: one group a work tree, whatever repository it belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    /// Its root, which every session in it shares; a folder outside Git is its own.
    pub root: PathBuf,
    /// The root's folder, as a header names it.
    pub name: SharedString,
    /// The branch its sessions are on, while one has read it.
    pub branch: Option<SharedString>,
    pub sessions: Vec<usize>,
}

/// The column's groups, by session index: sessions sharing a work tree stand under its header, each group where its first session stood.
pub fn groups(keys: &[Key<'_>]) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    let mut found: Vec<(&Path, usize)> = Vec::new();
    for (index, key) in keys.iter().enumerate() {
        match found.iter().find(|(at, _)| *at == key.root) {
            Some((_, group)) => {
                let group = &mut out[*group];
                group.sessions.push(index);
                if group.branch.is_none() {
                    group.branch = key.branch.map(SharedString::from);
                }
            }
            None => {
                found.push((key.root, out.len()));
                out.push(Group {
                    root: key.root.to_path_buf(),
                    name: name(key.root),
                    branch: key.branch.map(SharedString::from),
                    sessions: vec![index],
                });
            }
        }
    }
    out
}

/// The sessions in the order the column draws them, a group's rows where its header stands.
pub fn flattened(keys: &[Key<'_>]) -> Vec<usize> {
    groups(keys)
        .into_iter()
        .flat_map(|group| group.sessions)
        .collect()
}

/// The session `at` swaps with when it moves by `by`: the line above or below it, while its own work tree holds it.
pub fn neighbour(keys: &[Key<'_>], at: usize, by: isize) -> Option<usize> {
    let order = flattened(keys);
    let place = order.iter().position(|&index| index == at)?;
    let target = *order.get(place.checked_add_signed(by)?)?;
    (keys.get(at)?.root == keys.get(target)?.root).then_some(target)
}

/// The sessions of `group` whose folder's own changes name a file another folder's name too: edits to one file at once, as Tellurion's sidebar flags. Git names a work tree's changes under a folder, not the ones one shell made, so two sessions sitting in one folder share one set by construction: they are no clash. A clash is two folders of one work tree whose changes meet.
pub fn clashing(sessions: &[Session], group: &Group) -> HashSet<usize> {
    let folders: Vec<(&Path, Option<&HashSet<PathBuf>>)> = sessions
        .iter()
        .map(|session| (session.folder.as_path(), session.files.as_ref()))
        .collect();
    shared(&folders, &group.sessions)
}

/// The indices of `members` whose `folders` — a folder and the files it changed — meet in one file, a folder with no read taking no part; every session of a folder that meets another is named, not one of them alone. A folder is made real before it is grouped by, as its files already are: two sessions naming one folder apart share a set and must count as one folder, and a folder with no real path was never read, so it keeps its own name and has no files to clash with.
fn shared(folders: &[(&Path, Option<&HashSet<PathBuf>>)], members: &[usize]) -> HashSet<usize> {
    let real: Vec<PathBuf> = folders
        .iter()
        .map(|(folder, _)| {
            folder
                .canonicalize()
                .unwrap_or_else(|_| folder.to_path_buf())
        })
        .collect();
    let mut seen: HashMap<&Path, HashMap<&Path, Vec<usize>>> = HashMap::new();
    for &index in members {
        let (Some((_, changed)), Some(folder)) = (folders.get(index), real.get(index)) else {
            continue;
        };
        let Some(changed) = changed else {
            continue;
        };
        for file in *changed {
            seen.entry(file.as_path())
                .or_default()
                .entry(folder.as_path())
                .or_default()
                .push(index);
        }
    }
    seen.into_values()
        .filter(|at| at.len() > 1)
        .flat_map(|at| at.into_values().flatten())
        .collect()
}

/// The work tree's folder, on one line.
fn name(root: &Path) -> SharedString {
    let name = root.file_name().map_or_else(
        || root.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    one_line(&name).into()
}

/// The work trees whose groups are folded away.
#[derive(Default)]
pub struct Folded(HashSet<PathBuf>);

impl Folded {
    /// Whether `root`'s group is folded.
    pub fn has(&self, root: &Path) -> bool {
        self.0.contains(root)
    }

    /// Unfolds `root`'s group, so a session just shown is seen.
    pub fn unfold(&mut self, root: &Path) {
        self.0.remove(root);
    }

    /// Folds `root`'s group, or unfolds it.
    pub fn toggle(&mut self, root: &Path) {
        if !self.0.remove(root) {
            self.0.insert(root.to_path_buf());
        }
    }
}

/// A work tree's header: its folder over its branch, what its sessions are doing, and a press that folds them.
pub fn header(
    workspace: &Entity<Workspace>,
    group: &Group,
    at: usize,
    folded: bool,
    current: bool,
    sessions: &[Session],
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let said = doing(group, sessions, cx).join(" · ");
    let clash = !clashing(sessions, group).is_empty();
    let (hover, info) = (theme.colors.hover, theme.colors.info);
    let subtle = theme.colors.fg_subtle;
    let name = if current {
        theme.colors.fg
    } else {
        theme.colors.fg_muted
    };
    let badge = worktree_shortcut(at + 1);
    let branch = group.branch.clone();
    let key = group.root.clone();
    let this = workspace.clone();
    div()
        .id(("session-group", at))
        .relative()
        .flex()
        .items_center()
        .gap_1()
        .px_2()
        .py_1()
        .rounded(theme.radius(Radius::Sm))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .when(at > 0, |header| header.mt_4())
        .on_click(move |_, _, cx| this.update(cx, |this, cx| this.fold(&key, cx)))
        .when(current, |header| {
            header.child(
                div()
                    .absolute()
                    .left_0()
                    .top_1()
                    .bottom_1()
                    .w(px(2.))
                    .rounded_full()
                    .bg(theme.colors.accent),
            )
        })
        .child(Icon::new(chevron(folded)).size(IconSize::Xs).color(subtle))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .min_w_0()
                .flex_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .min_w_0()
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(theme.text_size(TextSize::Md))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(name)
                                .child(group.name.clone()),
                        )
                        .children(clash.then(|| {
                            Icon::new(IconName::File)
                                .size(IconSize::Xs)
                                .color(theme.colors.warning)
                        }))
                        .children(badge.map(|keys| {
                            div()
                                .flex_none()
                                .text_size(theme.text_size(TextSize::Xs))
                                .text_color(subtle)
                                .child(keys)
                        })),
                )
                .children((branch.is_some() || !said.is_empty()).then(|| {
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .min_w_0()
                        .text_size(theme.text_size(TextSize::Xs))
                        .children(branch.map(|branch| {
                            div()
                                .flex()
                                .items_center()
                                .gap_0p5()
                                .min_w_0()
                                .flex_1()
                                .child(
                                    Icon::new(IconName::GitBranch)
                                        .size(IconSize::Xs)
                                        .color(info),
                                )
                                .child(div().min_w_0().truncate().text_color(info).child(branch))
                        }))
                        .children(
                            (!said.is_empty())
                                .then(|| div().min_w_0().truncate().text_color(subtle).child(said)),
                        )
                })),
        )
        .into_any_element()
}

fn chevron(folded: bool) -> IconName {
    if folded {
        IconName::ChevronRight
    } else {
        IconName::ChevronDown
    }
}

/// The keys that show work tree `place` of the column directly: Cmd-Alt on macOS, Ctrl-Alt off it, for the first nine.
fn worktree_shortcut(place: usize) -> Option<String> {
    let mark = if cfg!(target_os = "macos") {
        "⌥⌘"
    } else {
        "⌃⌥"
    };
    (place <= 9).then(|| format!("{mark}{place}"))
}

/// What the group's sessions are doing, as a header says it, and how many run an agent, and whether two of them edit one file.
fn doing(group: &Group, sessions: &[Session], cx: &App) -> Vec<String> {
    let (mut counts, mut agents) = ([0usize; 4], 0);
    let (mut ahead, mut behind) = (0u32, 0u32);
    for &index in &group.sessions {
        let session = &sessions[index];
        let at = match session.looks(cx) {
            Some(Look::Working(_)) => Some(0),
            Some(Look::Waiting) => Some(1),
            Some(Look::Done) => Some(2),
            Some(Look::Error) => Some(3),
            Some(Look::Idle) | None => None,
        };
        if let Some(at) = at {
            counts[at] += 1;
        }
        agents += usize::from(crate::sessions::status::agent(session, cx).is_some());
        if let Some(summary) = &session.summary {
            ahead = ahead.max(summary.ahead);
            behind = behind.max(summary.behind);
        }
    }
    let clash = clashing(sessions, group).len();
    said(counts, agents, ahead, behind, clash)
}

/// What a header says of `counts` — working, waiting, done, failed — and of the agents, a state no session is in left out, of the branch's lead or lag on its upstream, and of `clash` sessions editing one file.
fn said(counts: [usize; 4], agents: usize, ahead: u32, behind: u32, clash: usize) -> Vec<String> {
    let told = counts
        .into_iter()
        .zip(["working", "waiting", "done", "failed"])
        .filter(|(count, _)| *count > 0)
        .map(|(count, word)| format!("{count} {word}"));
    let agents =
        (agents > 0).then(|| format!("{agents} agent{}", if agents == 1 { "" } else { "s" }));
    let ahead = (ahead > 0 || behind > 0).then(|| format!("↑{ahead}/↓{behind}"));
    let clash = (clash > 0).then(|| format!("{clash} editing same file"));
    told.chain(agents).chain(ahead).chain(clash).collect()
}

#[cfg(test)]
mod tests;
