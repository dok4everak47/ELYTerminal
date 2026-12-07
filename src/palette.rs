//! The command palette: the keymap's own commands in a searchable overlay.

use ely_gpui_component::forms::{InputEvent, TextInput};
use gpui::{
    Action, App, AppContext, Context, Entity, FocusHandle, Focusable, KeyBinding, KeyContext,
    NoAction, ScrollHandle, SharedString, Subscription, Window, actions,
};

use crate::settings::window::terminal::listed;
use crate::{term::input, workspace};

/// The first key the main window's terminal binds to `action`, as the shortcuts page writes it.
fn keys_of(action: &dyn Action, cx: &App) -> Option<String> {
    let stack = [workspace::CONTEXT, input::CONTEXT]
        .map(|name| KeyContext::parse(name).expect("a context name parses"));
    let keymap = cx.key_bindings();
    let keymap = keymap.borrow();
    for binding in keymap.bindings_for_action(action) {
        let applies = binding
            .predicate()
            .is_none_or(|predicate| (1..=stack.len()).any(|depth| predicate.eval(&stack[..depth])));
        if applies {
            let strokes: Vec<String> = binding
                .keystrokes()
                .iter()
                .map(|key| key.unparse())
                .collect();
            return Some(strokes.join(" "));
        }
    }
    None
}

pub mod matching;
#[cfg(test)]
mod tests;
mod view;

/// The overlay's key context; Ely's input sits under it.
pub const CONTEXT: &str = "Palette";

actions!(
    terminai,
    [
        TogglePalette,
        PaletteUp,
        PaletteDown,
        PaletteConfirm,
        PaletteCancel
    ]
);

/// Binds the palette's keys after Ely's, so its deeper context wins over the input's own.
pub fn bind_keys(cx: &mut App) {
    let toggle = if cfg!(target_os = "macos") {
        "cmd-shift-p"
    } else {
        "ctrl-shift-p"
    };
    let input = format!("{CONTEXT} > ElyInput");
    cx.bind_keys([
        KeyBinding::new(toggle, TogglePalette, None),
        KeyBinding::new("up", PaletteUp, Some(input.as_str())),
        KeyBinding::new("down", PaletteDown, Some(input.as_str())),
        KeyBinding::new("enter", PaletteConfirm, Some(input.as_str())),
        KeyBinding::new("escape", PaletteCancel, Some(input.as_str())),
    ]);
    cx.bind_keys(
        ["tab", "shift-tab", "f6", "shift-f6"]
            .map(|key| KeyBinding::new(key, NoAction, Some(input.as_str()))),
    );
}

/// A command the palette can run, as the settings page lists it.
type Command = (&'static str, &'static str, Box<dyn Action>);

/// A session the palette can show, as it stood when the palette opened.
#[derive(Clone, Debug)]
pub struct SessionRow {
    pub pid: usize,
    pub title: String,
    pub folder: String,
    pub agent: Option<String>,
    pub waiting: bool,
}

impl SessionRow {
    pub fn new(
        pid: usize,
        title: String,
        folder: String,
        agent: Option<String>,
        waiting: bool,
    ) -> Self {
        Self {
            pid,
            title,
            folder,
            agent,
            waiting,
        }
    }

    /// The line under the title: the folder, the agent and whether it waits.
    pub fn detail(&self) -> String {
        let mut parts = vec![self.folder.clone()];
        if let Some(agent) = &self.agent {
            parts.push(agent.clone());
        }
        if self.waiting {
            parts.push("waiting".into());
        }
        parts.join(" · ")
    }
}

/// The row chosen before a refresh, named so it survives a new list: a command's place, or a session's pid.
#[derive(Clone, Copy, Debug)]
enum Keep {
    Command(usize),
    Session(usize),
}

/// What a row runs: a command, or the session it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    Command(usize),
    Session(usize),
}

/// The rows `query` matches: the sessions first under Sessions, then the commands by their groups.
fn picks(sessions: &[SessionRow], commands: &[(&str, &str)], query: &str) -> Vec<Pick> {
    let mut found: Vec<(usize, i32)> = sessions
        .iter()
        .enumerate()
        .filter_map(|(at, session)| {
            let mut fields = vec![
                session.title.as_str(),
                session.folder.as_str(),
                session.agent.as_deref().unwrap_or(""),
            ];
            if session.waiting {
                fields.push("waiting");
            }
            matching::score_fields(&fields, query).map(|score| (at, score))
        })
        .collect();
    found.sort_by_key(|(at, score)| (-*score, *at));
    let mut picks: Vec<Pick> = found.into_iter().map(|(at, _)| Pick::Session(at)).collect();
    picks.extend(
        matching::filter(commands, query)
            .into_iter()
            .map(Pick::Command),
    );
    picks
}

/// The session a palette row asks to show.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = terminai, no_json)]
pub struct ShowSession(pub usize);

/// The palette's state: its query, its matches and the focus it will give back.
pub struct Palette {
    query: Entity<TextInput>,
    commands: Vec<Command>,
    /// The key each command is bound to, where one is.
    keys: Vec<Option<SharedString>>,
    sessions: Vec<SessionRow>,
    hits: Vec<Pick>,
    selected: Option<usize>,
    /// The results' scroll, so a chosen row follows the keys past the box.
    scroll: ScrollHandle,
    open: bool,
    restore: Option<FocusHandle>,
    _typed: Subscription,
}

impl Palette {
    /// The overlay starts closed, with the shortcuts' own command list.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query =
            cx.new(|cx| TextInput::new(window, cx).placeholder("Search sessions and commands"));
        let typed = cx.subscribe(&query, |this, input, event: &InputEvent, cx| {
            if let InputEvent::Changed = event {
                let text = input.read(cx).text().to_string();
                this.changed(&text, cx);
            }
        });
        let commands = listed();
        let keys = commands
            .iter()
            .map(|(_, _, action)| keys_of(action.as_ref(), cx).map(SharedString::from))
            .collect();
        let hits = (0..commands.len()).map(Pick::Command).collect();
        Self {
            query,
            commands,
            keys,
            sessions: Vec::new(),
            hits,
            selected: None,
            scroll: ScrollHandle::new(),
            open: false,
            restore: None,
            _typed: typed,
        }
    }

    /// Reads the sessions as they are; a row already chosen stays chosen where it still shows.
    pub fn set_sessions(&mut self, sessions: Vec<SessionRow>, cx: &mut Context<Self>) {
        let keep = self
            .selected
            .and_then(|at| self.hits.get(at).copied())
            .and_then(|pick| self.keep(pick));
        self.sessions = sessions;
        if self.open {
            let text = self.query.read(cx).text().to_string();
            self.refilter(&text, keep, cx);
        }
    }

    /// The chosen row, named to survive a new list.
    fn keep(&self, pick: Pick) -> Option<Keep> {
        match pick {
            Pick::Command(at) => Some(Keep::Command(at)),
            Pick::Session(at) => self
                .sessions
                .get(at)
                .map(|session| Keep::Session(session.pid)),
        }
    }

    /// Where a kept row sits among the hits now.
    fn kept_at(&self, keep: Keep) -> Option<usize> {
        self.hits.iter().position(|pick| match (keep, *pick) {
            (Keep::Command(kept), Pick::Command(at)) => kept == at,
            (Keep::Session(pid), Pick::Session(at)) => self
                .sessions
                .get(at)
                .is_some_and(|session| session.pid == pid),
            _ => false,
        })
    }

    /// The query field, so its text is cleared outside this entity's update.
    pub fn query(&self) -> Entity<TextInput> {
        self.query.clone()
    }

    /// A press of the key opens the palette, or closes it while it shows.
    pub fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open {
            self.close(window, cx);
        } else {
            let restore = window.focused(&*cx);
            self.open(restore, window, cx);
        }
    }

    fn open(&mut self, restore: Option<FocusHandle>, window: &mut Window, cx: &mut Context<Self>) {
        self.restore = restore;
        self.open = true;
        self.changed("", cx);
        window.focus(&self.query.focus_handle(cx), cx);
        log::info!("palette: opened");
        cx.notify();
    }

    /// Gives the focus back before the overlay goes, so a command reaches its own handler.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        self.open = false;
        if let Some(handle) = self.restore.take() {
            window.focus(&handle, cx);
        }
        log::info!("palette: closed");
        cx.notify();
    }

    /// The heading a row shows under.
    fn group(&self, pick: Pick) -> &'static str {
        match pick {
            Pick::Command(at) => self.commands[at].0,
            Pick::Session(_) => "Sessions",
        }
    }

    /// The row's place among the children drawn: each heading is one too.
    fn child_at(&self, hit: usize) -> usize {
        let mut child = 0;
        let mut last: Option<&str> = None;
        for (at, pick) in self.hits.iter().enumerate() {
            let group = self.group(*pick);
            if last != Some(group) {
                child += 1;
                last = Some(group);
            }
            if at == hit {
                return child;
            }
            child += 1;
        }
        child
    }

    /// Keeps the chosen row inside the box.
    fn follow(&self) {
        if let Some(at) = self.selected {
            self.scroll.scroll_to_item(self.child_at(at));
        }
    }

    fn changed(&mut self, text: &str, cx: &mut Context<Self>) {
        self.refilter(text, None, cx);
    }

    fn refilter(&mut self, text: &str, keep: Option<Keep>, cx: &mut Context<Self>) {
        let names: Vec<(&str, &str)> = self
            .commands
            .iter()
            .map(|(group, name, _)| (*group, *name))
            .collect();
        self.hits = picks(&self.sessions, &names, text);
        self.selected = keep
            .and_then(|keep| self.kept_at(keep))
            .or_else(|| (!self.hits.is_empty()).then_some(0));
        self.follow();
        cx.notify();
    }

    fn step(&mut self, delta: i32, cx: &mut Context<Self>) {
        self.selected = matching::move_selection(self.selected, self.hits.len(), delta);
        self.follow();
        cx.notify();
    }

    /// Runs the selected command, closing and restoring focus before it is dispatched.
    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shown) = self.selected else {
            return;
        };
        let Some(pick) = self.hits.get(shown).copied() else {
            return;
        };
        match pick {
            Pick::Command(at) => {
                let action = self.commands[at].2.boxed_clone();
                let name = self.commands[at].1;
                self.close(window, cx);
                log::info!("palette: runs {name}");
                window.dispatch_action(action, &mut *cx);
            }
            Pick::Session(at) => {
                let pid = self.sessions[at].pid;
                let title = self.sessions[at].title.clone();
                self.close(window, cx);
                log::info!("palette: shows session {pid}, {title:?}");
                window.dispatch_action(Box::new(ShowSession(pid)), &mut *cx);
            }
        }
    }
}
