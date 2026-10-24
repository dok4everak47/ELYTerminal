//! The Dock badge: how many sessions wait on you or finished unseen, as Tellurion's sidebar counts them.

#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "macos")]
use std::{cell::RefCell, rc::Rc};

#[cfg(target_os = "macos")]
use crate::workspace::Workspace;
#[cfg(target_os = "macos")]
use gpui::App;

/// How many sessions wait on you or finished unseen; none leaves the Dock bare.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    /// They started waiting on you.
    pub waiting: usize,
    /// They finished while another session was shown.
    pub unseen: usize,
}

impl Count {
    /// What the Dock badge says: the count, or nothing while neither stands.
    pub fn label(self) -> Option<String> {
        let all = self.waiting + self.unseen;
        (all > 0).then(|| all.to_string())
    }
}

/// Sets the Dock badge from every terminal window's sessions, as they change. macOS alone: gpui has no badge, and no other system's dock takes one.
#[cfg(target_os = "macos")]
pub fn follow(cx: &mut App) {
    let worn: Rc<RefCell<Option<String>>> = Rc::default();
    let sync = {
        let worn = worn.clone();
        move |cx: &mut App| {
            let mut count = Count::default();
            for window in cx.windows() {
                let Some(workspace) = window.downcast::<Workspace>() else {
                    continue;
                };
                let Ok(entity) = workspace.entity(cx) else {
                    continue;
                };
                for session in entity.read(cx).sessions() {
                    count.waiting += usize::from(session.waiting);
                    count.unseen += usize::from(session.unseen);
                }
            }
            let label = count.label();
            if label == *worn.borrow() {
                return;
            }
            log::info!("app: the Dock badge says {label:?}");
            *worn.borrow_mut() = label.clone();
            macos::set(label.as_deref());
        }
    };
    sync(cx);
    for window in cx.windows() {
        let Some(workspace) = window.downcast::<Workspace>() else {
            continue;
        };
        let Ok(entity) = workspace.entity(cx) else {
            continue;
        };
        cx.observe(&entity, {
            let sync = sync.clone();
            move |_, cx| sync(cx)
        })
        .detach();
    }
}

#[cfg(not(target_os = "macos"))]
pub fn follow(_: &mut gpui::App) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_badge_says_the_count_or_nothing() {
        assert_eq!(Count::default().label(), None);
        assert_eq!(
            Count {
                waiting: 2,
                unseen: 1
            }
            .label(),
            Some("3".into()),
            "both count as one number"
        );
        assert_eq!(
            Count {
                waiting: 0,
                unseen: 1
            }
            .label(),
            Some("1".into())
        );
        assert_eq!(
            Count {
                waiting: 1,
                unseen: 0
            }
            .label(),
            Some("1".into())
        );
    }
}
