//! The overlay that opens a session where the owner says, running what he says.

use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};

use ely_gpui_component::forms::{InputEvent, TextInput};
use gpui::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyBinding,
    SharedString, Subscription, Window, actions,
};

#[cfg(test)]
mod tests;
pub mod view;

/// The overlay's key context, its inputs' under it.
pub const CONTEXT: &str = "Launcher";
pub const INPUT: &str = "Launcher > ElyInput";

actions!(terminai, [OpenFolder, LauncherConfirm, LauncherCancel]);

/// The agents the row's menu offers, each only where `PATH` holds its program.
pub const AGENTS: [(&str, &str); 4] = [
    ("Claude Code", "claude"),
    ("Codex", "codex"),
    ("DeepSeek Harness", "dsh"),
    ("Hermes", "hermes"),
];

/// What the overlay asks for once its fields pass.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LauncherEvent {
    /// A session in `folder`, running `command` at its first prompt when one is asked for.
    Open {
        folder: PathBuf,
        command: Option<String>,
    },
}

/// The overlay's state: its two fields, the reason it stays open, and the focus it gives back.
pub struct Launcher {
    folder: Entity<TextInput>,
    command: Entity<TextInput>,
    error: Option<SharedString>,
    open: bool,
    restore: Option<FocusHandle>,
    _folder: Subscription,
    _command: Subscription,
}

impl EventEmitter<LauncherEvent> for Launcher {}

/// Binds the overlay's keys after Ely's, so its deeper context wins over the inputs' own.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("enter", LauncherConfirm, Some(INPUT)),
        KeyBinding::new("escape", LauncherCancel, Some(INPUT)),
        KeyBinding::new("escape", LauncherCancel, Some(CONTEXT)),
    ]);
}

/// The agents among [`AGENTS`] whose program the user's `PATH` holds, read once.
pub fn installed() -> &'static [(&'static str, &'static str)] {
    static FOUND: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();
    FOUND.get_or_init(|| {
        AGENTS
            .into_iter()
            .filter(|(_, program)| crate::settings::installed(program))
            .collect()
    })
}

impl Launcher {
    /// The overlay starts closed, its fields empty.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let folder = cx.new(|cx| TextInput::new(window, cx).placeholder("~/Project/TermiNai"));
        let command =
            cx.new(|cx| TextInput::new(window, cx).placeholder("Empty runs the shell alone"));
        let _folder = cx.subscribe(&folder, |this, _, event: &InputEvent, cx| {
            if let InputEvent::Changed = event {
                this.error = None;
                cx.notify();
            }
        });
        let _command = cx.subscribe(&command, |this, _, event: &InputEvent, cx| {
            if let InputEvent::Changed = event {
                this.error = None;
                cx.notify();
            }
        });
        Self {
            folder,
            command,
            error: None,
            open: false,
            restore: None,
            _folder,
            _command,
        }
    }

    /// A press of the key opens the overlay over `folder`, or closes it while it shows.
    pub fn toggle(
        &mut self,
        folder: &Path,
        command: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.open {
            self.close(window, cx);
        } else {
            self.show(folder, command, window, cx);
        }
    }

    fn show(
        &mut self,
        folder: &Path,
        command: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_with(folder, command, None, window, cx);
    }

    /// Shows the overlay again with the reason the session did not open.
    pub fn show_problem(
        &mut self,
        folder: &Path,
        command: Option<&str>,
        problem: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_with(
            folder,
            command,
            Some(problem.to_string().into()),
            window,
            cx,
        );
    }

    fn show_with(
        &mut self,
        folder: &Path,
        command: Option<&str>,
        error: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.restore = window.focused(&*cx);
        self.open = true;
        self.error = error;
        let text = folder.display().to_string();
        let kept = command.unwrap_or_default().to_string();
        self.folder.update(cx, |input, cx| {
            input.set_text(text, cx);
            let len = input.text().len();
            input.select(0..len, cx);
        });
        self.command
            .update(cx, |input, cx| input.set_text(kept, cx));
        window.focus(&self.folder.focus_handle(cx), cx);
        log::info!("launcher: opened over {}", folder.display());
        cx.notify();
    }

    /// Closes the overlay and gives the focus back before it goes.
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = false;
        if let Some(restore) = self.restore.take() {
            window.focus(&restore, cx);
        }
        log::info!("launcher: closed");
        cx.notify();
    }

    /// Reads the fields; a folder that is none keeps the overlay and says why.
    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let said = self.folder.read(cx).text().trim().to_string();
        let command = self.command.read(cx).text().trim().to_string();
        let Some(home) = dirs::home_dir() else {
            self.error = Some("This machine names no home folder.".into());
            cx.notify();
            return;
        };
        let folder = match crate::paths::read(&said, &home) {
            Ok(folder) => folder,
            Err(error) => {
                self.error = Some(format!("{error:#}").into());
                cx.notify();
                return;
            }
        };
        if let Err(error) = one_line(&command) {
            self.error = Some(format!("{error:#}").into());
            cx.notify();
            return;
        }
        self.close(window, cx);
        let command = (!command.is_empty()).then_some(command);
        log::info!(
            "launcher: {} with {}",
            folder.display(),
            command.as_deref().unwrap_or("the shell")
        );
        cx.emit(LauncherEvent::Open { folder, command });
    }
}

/// A command of one line, which the shell reads as one.
fn one_line(command: &str) -> anyhow::Result<()> {
    anyhow::ensure!(
        !command.contains(['\n', '\r']),
        "the command runs more than one line"
    );
    Ok(())
}
