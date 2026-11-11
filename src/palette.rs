//! The command palette: the keymap's own commands in a searchable overlay.

use ely_gpui_component::forms::{InputEvent, TextInput};
use gpui::{
    Action, App, AppContext, Context, Entity, FocusHandle, Focusable, KeyBinding, NoAction,
    Subscription, Window, actions,
};

use crate::settings::window::terminal::listed;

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

/// The palette's state: its query, its matches and the focus it will give back.
pub struct Palette {
    query: Entity<TextInput>,
    commands: Vec<Command>,
    hits: Vec<usize>,
    selected: Option<usize>,
    open: bool,
    restore: Option<FocusHandle>,
    _typed: Subscription,
}

impl Palette {
    /// The overlay starts closed, with the shortcuts' own command list.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = cx.new(|cx| TextInput::new(window, cx).placeholder("Search commands"));
        let typed = cx.subscribe(&query, |this, input, event: &InputEvent, cx| {
            if let InputEvent::Changed = event {
                let text = input.read(cx).text().to_string();
                this.changed(&text, cx);
            }
        });
        let commands = listed();
        let hits = (0..commands.len()).collect();
        Self {
            query,
            commands,
            hits,
            selected: None,
            open: false,
            restore: None,
            _typed: typed,
        }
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
        self.query.update(cx, |input, cx| input.set_text("", cx));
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

    fn changed(&mut self, text: &str, cx: &mut Context<Self>) {
        let names: Vec<(&str, &str)> = self
            .commands
            .iter()
            .map(|(group, name, _)| (*group, *name))
            .collect();
        self.hits = matching::filter(&names, text);
        self.selected = (!self.hits.is_empty()).then_some(0);
        cx.notify();
    }

    fn step(&mut self, delta: i32, cx: &mut Context<Self>) {
        self.selected = matching::move_selection(self.selected, self.hits.len(), delta);
        cx.notify();
    }

    /// Runs the selected command, closing and restoring focus before it is dispatched.
    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shown) = self.selected else {
            return;
        };
        let Some(&at) = self.hits.get(shown) else {
            return;
        };
        let action = self.commands[at].2.boxed_clone();
        let name = self.commands[at].1;
        self.close(window, cx);
        log::info!("palette: runs {name}");
        window.dispatch_action(action, &mut *cx);
    }
}
