use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use ely_gpui_component::{
    primitives::{Icon, IconName},
    theme::{ActiveTheme, IconSize, Radius, TextSize},
};
use gpui::{
    AnyElement, App, Entity, FontWeight, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, prelude::*,
};

use super::{Look, Session, one_line};
use crate::workspace::Workspace;

/// A repository's sessions, as the column groups them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub root: PathBuf,
    /// The root's folder, as a header shows it.
    pub name: SharedString,
    pub sessions: Vec<usize>,
}

/// A line of the column: a session on its own, or a repository's sessions under their header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    Session(usize),
    Group(Group),
}

/// The column's lines, by session index: sessions sharing a work tree group under it while two of them do, each line where its first session stood.
pub fn rows(roots: &[Option<&Path>]) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let mut found: Vec<(&Path, usize)> = Vec::new();
    for (index, root) in roots.iter().enumerate() {
        let Some(root) = root else {
            rows.push(Row::Session(index));
            continue;
        };
        let shared = roots.iter().filter(|other| **other == Some(*root)).count() > 1;
        if !shared {
            rows.push(Row::Session(index));
            continue;
        }
        match found.iter().find(|(at, _)| *at == *root) {
            Some((_, group)) => {
                if let Row::Group(group) = &mut rows[*group] {
                    group.sessions.push(index);
                }
            }
            None => {
                found.push((root, rows.len()));
                rows.push(Row::Group(Group {
                    root: root.to_path_buf(),
                    name: name(root),
                    sessions: vec![index],
                }));
            }
        }
    }
    rows
}

/// The sessions in the order the column draws them, a group's rows where its header stands.
pub fn flattened(roots: &[Option<&Path>]) -> Vec<usize> {
    rows(roots)
        .into_iter()
        .flat_map(|row| match row {
            Row::Session(index) => vec![index],
            Row::Group(group) => group.sessions,
        })
        .collect()
}

/// The block session `at` stands in: its work tree while the tree has two sessions or more, else none.
fn block<'a>(roots: &[Option<&'a Path>], at: usize) -> Option<&'a Path> {
    let root = roots.get(at).copied().flatten()?;
    (roots.iter().filter(|other| **other == Some(root)).count() > 1).then_some(root)
}

/// The session `at` swaps with when it moves by `by`: the line above or below it, while its own block holds it.
pub fn neighbour(roots: &[Option<&Path>], at: usize, by: isize) -> Option<usize> {
    let order = flattened(roots);
    let place = order.iter().position(|&index| index == at)?;
    let target = *order.get(place.checked_add_signed(by)?)?;
    (block(roots, at) == block(roots, target)).then_some(target)
}

/// The root's folder, on one line.
fn name(root: &Path) -> SharedString {
    let name = root.file_name().map_or_else(
        || root.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    one_line(&name).into()
}

/// The repositories whose groups are folded away.
#[derive(Default)]
pub struct Folded(HashSet<PathBuf>);

impl Folded {
    /// Whether `root`'s group is folded.
    pub fn has(&self, root: &Path) -> bool {
        self.0.contains(root)
    }

    /// Folds `root`'s group, or unfolds it.
    pub fn toggle(&mut self, root: &Path) {
        if !self.0.remove(root) {
            self.0.insert(root.to_path_buf());
        }
    }
}

/// A repository's header: its folder, what its sessions are doing, and a press that folds them.
pub fn header(
    workspace: &Entity<Workspace>,
    group: &Group,
    at: usize,
    folded: bool,
    sessions: &[Session],
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let said = doing(group, sessions, cx).join(" · ");
    let (hover, color) = (theme.colors.hover, theme.colors.fg_muted);
    let root = group.root.clone();
    let this = workspace.clone();
    div()
        .id(("session-group", at))
        .flex()
        .items_center()
        .gap_1()
        .px_2()
        .py_1()
        .rounded(theme.radius(Radius::Sm))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .text_size(theme.text_size(TextSize::Xs))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color)
        .on_click(move |_, _, cx| this.update(cx, |this, cx| this.fold(&root, cx)))
        .child(Icon::new(chevron(folded)).size(IconSize::Xs))
        .child(group.name.clone())
        .children((!said.is_empty()).then(|| div().child(said)))
        .into_any_element()
}

fn chevron(folded: bool) -> IconName {
    if folded {
        IconName::ChevronRight
    } else {
        IconName::ChevronDown
    }
}

/// What the group's sessions are doing, as a header says it, and how many run an agent.
fn doing(group: &Group, sessions: &[Session], cx: &App) -> Vec<String> {
    let (mut counts, mut agents) = ([0usize; 4], 0);
    let (mut ahead, mut behind) = (0u32, 0u32);
    for index in &group.sessions {
        let session = &sessions[*index];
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
    said(counts, agents, ahead, behind)
}

/// What a header says of `counts` — working, waiting, done, failed — and of the agents, a state no session is in left out, and of the branch's lead or lag on its upstream.
fn said(counts: [usize; 4], agents: usize, ahead: u32, behind: u32) -> Vec<String> {
    let told = counts
        .into_iter()
        .zip(["working", "waiting", "done", "failed"])
        .filter(|(count, _)| *count > 0)
        .map(|(count, word)| format!("{count} {word}"));
    let agents =
        (agents > 0).then(|| format!("{agents} agent{}", if agents == 1 { "" } else { "s" }));
    let ahead = (ahead > 0 || behind > 0).then(|| format!("↑{ahead}/↓{behind}"));
    told.chain(agents).chain(ahead).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_work_tree_s_sessions_group_where_its_first_one_stood() {
        let roots = [
            Some(Path::new("/w/ely")),
            None,
            Some(Path::new("/w/ely")),
            Some(Path::new("/w/other")),
        ];
        let rows = rows(&roots);
        let group = Group {
            root: PathBuf::from("/w/ely"),
            name: "ely".into(),
            sessions: vec![0, 2],
        };
        assert_eq!(
            rows,
            vec![Row::Group(group), Row::Session(1), Row::Session(3)]
        );
    }

    #[test]
    fn a_work_tree_with_one_session_lists_it_alone() {
        assert_eq!(
            rows(&[Some(Path::new("/w/ely")), None]),
            vec![Row::Session(0), Row::Session(1)]
        );
    }

    #[test]
    fn a_move_swaps_the_line_above_or_below_and_never_leaves_the_block() {
        let ely = Some(Path::new("/w/ely"));
        let other = Some(Path::new("/w/other"));
        let roots = [ely, other, ely];
        assert_eq!(
            flattened(&roots),
            [0, 2, 1],
            "a group's rows stand together"
        );
        assert_eq!(neighbour(&roots, 2, -1), Some(0), "A2 rises past A0");
        assert_eq!(neighbour(&roots, 0, 1), Some(2), "A0 falls past A2");
        assert_eq!(neighbour(&roots, 1, -1), None, "B1 stands alone");
        assert_eq!(neighbour(&roots, 2, 1), None, "A2 ends its group");
        let singles = [None, None];
        assert_eq!(neighbour(&singles, 1, -1), Some(0), "two alone swap");
        let one_group = [None, ely, ely, None];
        assert_eq!(neighbour(&one_group, 3, -1), None, "a group lies between");
        assert_eq!(
            neighbour(&one_group, 1, -1),
            None,
            "no line above the header"
        );
        assert_eq!(neighbour(&roots, 0, -1), None, "nothing above the first");
    }

    #[test]
    fn a_root_s_name_shows_each_control_character_as_its_picture() {
        assert_eq!(name(Path::new("/w/a\nb")), "a␊b");
        assert_eq!(name(Path::new("/")), "/");
    }

    #[test]
    fn a_header_counts_each_state_where_it_stands_then_the_agents() {
        assert_eq!(
            said([2, 1, 0, 0], 0, 0, 0).join(" · "),
            "2 working · 1 waiting"
        );
        assert_eq!(
            said([0, 0, 3, 1], 1, 0, 0).join(" · "),
            "3 done · 1 failed · 1 agent"
        );
        assert_eq!(said([0, 0, 0, 0], 2, 0, 0).join(" · "), "2 agents");
        assert!(said([0, 0, 0, 0], 0, 0, 0).is_empty());
    }

    #[test]
    fn a_header_names_its_branch_s_lead_and_lag_on_its_upstream() {
        assert_eq!(said([0, 0, 0, 0], 0, 3, 1).join(" · "), "↑3/↓1");
        assert_eq!(said([1, 0, 0, 0], 0, 0, 0).join(" · "), "1 working");
    }
}
