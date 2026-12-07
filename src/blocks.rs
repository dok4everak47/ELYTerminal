//! The command blocks panel: the shown session's recent commands.

use std::time::Instant;

use ely_gpui_component::forms::{InputEvent, TextInput};
use gpui::{
    AppContext, Context, Entity, EntityId, EventEmitter, Pixels, Point, Subscription, Window,
};

use crate::term::{Block, TerminalView};

#[cfg(test)]
mod tests;
mod view;

/// How many commands a session keeps; past this the oldest goes.
const MAX: usize = 100;

/// Which commands the list shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Failed,
}

impl Filter {
    pub(super) fn id(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Failed => "failed",
        }
    }
}

/// A command with the session it came from.
#[derive(Clone, Debug)]
struct Entry {
    session: u64,
    block: Block,
}

/// What a press on a block asks for.
#[derive(Clone, Debug)]
pub enum BlocksEvent {
    /// Its session, its menu, and this point of the window.
    Menu {
        session: u64,
        block: Block,
        at: Point<Pixels>,
    },
}

/// The blocks panel's state.
pub struct Blocks {
    entries: Vec<Entry>,
    shown: Option<u64>,
    terminal: Option<Entity<TerminalView>>,
    filter: Filter,
    search: String,
    query: Entity<TextInput>,
    _typed: Subscription,
}

impl EventEmitter<BlocksEvent> for Blocks {}

impl Blocks {
    /// The panel starts empty; the shown session's terminal arrives with `show`.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = cx.new(|cx| TextInput::new(window, cx).placeholder("Search commands"));
        let typed = cx.subscribe(&query, |this, input, event: &InputEvent, cx| {
            if let InputEvent::Changed = event {
                let text = input.read(cx).text().to_string();
                this.set_search(text, cx);
            }
        });
        Self {
            entries: Vec::new(),
            shown: None,
            terminal: None,
            filter: Filter::All,
            search: String::new(),
            query,
            _typed: typed,
        }
    }

    /// Adds a command its session reported, keeping the newest MAX.
    pub fn push(&mut self, session: EntityId, block: Block, cx: &mut Context<Self>) {
        let session = session.as_u64();
        self.entries.push(Entry { session, block });
        if self.entries.len() > MAX {
            self.entries.drain(..self.entries.len() - MAX);
        }
        if self.shown == Some(session) {
            cx.notify();
        }
    }

    /// Shows the commands of session `session` and gives the rows their jump target.
    pub fn show(
        &mut self,
        session: EntityId,
        terminal: Entity<TerminalView>,
        cx: &mut Context<Self>,
    ) {
        self.shown = Some(session.as_u64());
        self.terminal = Some(terminal);
        cx.notify();
    }

    fn set_search(&mut self, text: String, cx: &mut Context<Self>) {
        self.search = text;
        cx.notify();
    }

    fn set_filter(&mut self, filter: Filter, cx: &mut Context<Self>) {
        self.filter = filter;
        cx.notify();
    }

    fn clear(&mut self, cx: &mut Context<Self>) {
        if let Some(shown) = self.shown {
            self.entries.retain(|entry| entry.session != shown);
        }
        cx.notify();
    }

    /// Scrolls the shown terminal to the prompt a command was typed at.
    /// Asks for `block`'s menu at `at`, naming the session it came from.
    pub(super) fn ask(&self, block: Block, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(session) = self.shown else {
            log::error!("blocks: no session is shown, so {block:?} opens no menu");
            return;
        };
        cx.emit(BlocksEvent::Menu { session, block, at });
    }

    pub(crate) fn jump(&self, number: u32, cx: &mut Context<Self>) {
        if let Some(terminal) = &self.terminal {
            terminal.update(cx, |view, cx| view.scroll_to_block(number, cx));
        }
    }
}

/// The blocks to show, newest first, as the filter and search say.
fn select(entries: &[Entry], shown: Option<u64>, filter: Filter, search: &str) -> Vec<Block> {
    let needle = search.to_lowercase();
    entries
        .iter()
        .rev()
        .filter(|entry| Some(entry.session) == shown)
        .filter(|entry| match filter {
            Filter::All => true,
            Filter::Failed => failed(&entry.block),
        })
        .filter(|entry| entry.block.text.to_lowercase().contains(&needle))
        .map(|entry| entry.block.clone())
        .collect()
}

/// Whether a command ended with a failure.
fn failed(block: &Block) -> bool {
    block.ended.is_some_and(|code| code != 0)
}

/// How long ago a command ended, in the units a row shows.
fn ago(at: Instant, now: Instant) -> String {
    let seconds = now.saturating_duration_since(at).as_secs();
    match seconds {
        0..=59 => format!("{seconds}s ago"),
        60..=3599 => format!("{}m ago", seconds / 60),
        _ => format!("{}h ago", seconds / 3600),
    }
}
