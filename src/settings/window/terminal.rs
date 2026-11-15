use crate::settings::ClipboardWrite;
use ely_gpui_component::{
    buttons::{Button, SegmentedControl},
    feedback::InlineMessage,
    forms::{Copy, NumberInput, Paste, PathInput, SelectAll, Switch},
    primitives::Severity,
    settings::{KeyboardShortcutsList, SettingsRow, SettingsSection, Shortcut},
    theme::{ActiveTheme, ControlSize},
};
use gpui::{
    Action, App, AppContext as _, ClickEvent, Context, Div, Entity, KeyContext, ParentElement,
    SharedString, Styled, Window, div,
};

use super::{OpenSettings, SettingsWindow, choice, set, switch};
use crate::{
    agents,
    menus::{Bigger, Minimize, Quit, ResetSize, Smaller},
    palette::TogglePalette,
    settings::{CopyOnSelect, MiddleClick, OptionAsAlt, Pet, SCROLLBACK, SettingsStore, StartIn},
    term::input::{self, Find, NextPrompt, PreviousPrompt},
    updates::{self, Updates, VERSION},
    workspace::{
        self, CloseSession, LastSession, NewSession, NextSession, NextWorktree, PreviousSession,
        PreviousWorktree, SelectSession, SelectWorktree, ToggleMission, TogglePanel, ToggleQuick,
        ToggleSessions,
    },
};

/// Each way Option types Alt, its key and its name.
const OPTIONS: [(OptionAsAlt, &str, &str); 4] = [
    (OptionAsAlt::Off, "off", "Off"),
    (OptionAsAlt::Left, "left", "Left"),
    (OptionAsAlt::Right, "right", "Right"),
    (OptionAsAlt::Both, "both", "Both"),
];

/// Each way a selection copies, its key and its name.
const COPIES: [(CopyOnSelect, &str, &str); 4] = [
    (CopyOnSelect::None, "none", "None"),
    (CopyOnSelect::Selection, "selection", "Selection"),
    (CopyOnSelect::Clipboard, "clipboard", "Clipboard"),
    (CopyOnSelect::Both, "both", "Both"),
];

/// What a program's clipboard write does, its key and its name.
const WRITES: [(ClipboardWrite, &str, &str); 2] = [
    (ClipboardWrite::Allow, "allow", "Allow"),
    (ClipboardWrite::Ask, "ask", "Ask"),
];

/// Each thing the middle button does, its key and its name.
const MIDDLE: [(MiddleClick, &str, &str); 3] = [
    (MiddleClick::Selection, "selection", "Paste selection"),
    (MiddleClick::Clipboard, "clipboard", "Paste clipboard"),
    (MiddleClick::Nothing, "nothing", "Nothing"),
];

/// The pets the Pet choice offers, its key and its name.
const PETS: [(Pet, &str, &str); 2] = [(Pet::Ely, "ely", "Ely"), (Pet::Nai, "nai", "Nai")];

/// The names of the work trees Cmd-Alt and the digits show.
const WORKTREES: [&str; 9] = [
    "Work tree 1",
    "Work tree 2",
    "Work tree 3",
    "Work tree 4",
    "Work tree 5",
    "Work tree 6",
    "Work tree 7",
    "Work tree 8",
    "Work tree 9",
];

/// The names of the sessions a digit shows.
const PLACES: [&str; 8] = [
    "Session 1",
    "Session 2",
    "Session 3",
    "Session 4",
    "Session 5",
    "Session 6",
    "Session 7",
    "Session 8",
];

impl SettingsWindow {
    /// Shell, editor, start in, scrollback, Option as Alt on macOS, copy on select and the middle button, then the shortcuts.
    pub(super) fn terminal(&self, cx: &Context<Self>) -> Div {
        let settings = SettingsStore::get(cx);
        let this = cx.entity();
        let shell = div()
            .w(cx.theme().prose_width())
            .flex()
            .flex_col()
            .gap_1()
            .child(PathInput::new("settings-shell", &self.shell))
            .children((self.refused.clone()).map(|why| InlineMessage::new(Severity::Danger, why)));
        let editor = div()
            .w(cx.theme().prose_width())
            .flex()
            .flex_col()
            .gap_1()
            .child(PathInput::new("settings-editor", &self.editor))
            .children(
                (self.editor_refused.clone()).map(|why| InlineMessage::new(Severity::Danger, why)),
            );
        let start = match settings.start_in {
            StartIn::Home => "home",
            StartIn::Session => "session",
            StartIn::Closed => "closed",
            StartIn::Last => "last",
        };
        let start = SegmentedControl::new("settings-start-in", start)
            .segment("home", "Home", None)
            .segment("session", "Session's folder", None)
            .segment("closed", "Last closed", None)
            .segment("last", "Last quit", None)
            .size(ControlSize::Sm)
            .on_change({
                let this = this.clone();
                move |value, _, cx| start_in(&this, value, cx)
            });
        let lines = NumberInput::new(("scrollback", self.drafts), f64::from(settings.scrollback))
            .range(f64::from(*SCROLLBACK.start()), f64::from(*SCROLLBACK.end()))
            .step(1000.)
            .size(ControlSize::Sm)
            .on_commit({
                let this = this.clone();
                move |lines, _, cx| {
                    let lines = lines as u32;
                    set(&this, format!("scrollback is {lines}"), cx, |settings| {
                        settings.scrollback = lines
                    });
                }
            });
        let mut section = SettingsSection::new("Terminal")
            .row(SettingsRow::new("Shell").control(shell))
            .row(
                SettingsRow::new("Editor")
                    .description("Opens the shown session's folder, from its row")
                    .control(editor),
            )
            .row(SettingsRow::new("Start in").control(start))
            .row(SettingsRow::new("Scrollback lines").control(lines));
        // Off macOS, Alt is always Alt.
        if cfg!(target_os = "macos") {
            let option = choice(
                &this,
                "option_as_alt",
                &OPTIONS,
                settings.option_as_alt,
                |settings, option| settings.option_as_alt = option,
            );
            section = section.row(SettingsRow::new("Option as Alt").control(option));
        }
        let copy = choice(
            &this,
            "copy_on_select",
            &COPIES,
            settings.copy_on_select,
            |settings, copy| settings.copy_on_select = copy,
        );
        let writes = choice(
            &this,
            "clipboard_write",
            &WRITES,
            settings.clipboard_write,
            |settings, write| settings.clipboard_write = write,
        );
        let middle = choice(
            &this,
            "middle_click",
            &MIDDLE,
            settings.middle_click,
            |settings, click| settings.middle_click = click,
        );
        let resize = switch(
            &this,
            "window_resize",
            settings.window_resize,
            |settings, on| settings.window_resize = on,
        );
        let ely = switch(&this, "ely", settings.ely, |settings, on| settings.ely = on);
        let pet = choice(&this, "pet", &PETS, settings.pet, |settings, pet| {
            settings.pet = pet
        });
        let compact = switch(
            &this,
            "sessions_condensed",
            settings.sessions_condensed,
            |settings, on| settings.sessions_condensed = on,
        );
        let section = section
            .row(SettingsRow::new("Copy on select").control(copy))
            .row(
                SettingsRow::new("Clipboard writes")
                    .description("What a program's OSC 52 write does")
                    .control(writes),
            )
            .row(
                SettingsRow::new("Middle click")
                    .description("What the middle button pastes")
                    .control(middle),
            )
            .row(
                SettingsRow::new("Resize the window from a program")
                    .description("A program's `CSI 8 ; rows ; cols t` sets the window's cell grid")
                    .control(resize),
            )
            .row(
                SettingsRow::new("Compact sessions")
                    .description("Without its folder and activity bar")
                    .control(compact),
            )
            .row(
                SettingsRow::new("Ely")
                    .description("Peeks over the window, her face as your sessions are")
                    .control(ely),
            )
            .row(
                SettingsRow::new("Pet")
                    .description("Who peeks while Ely is on")
                    .control(pet),
            )
            .row(
                SettingsRow::new("Check for updates automatically")
                    .description("At start and once a day")
                    .control(auto_check(&this, settings.check_updates)),
            )
            .row(updates_row(cx))
            .row(hooks_row(
                &this,
                &self.hooks,
                self.hooks_ready,
                self.hooks_busy,
            ));
        let keys = SettingsSection::new("Shortcuts")
            .row(KeyboardShortcutsList::new(shortcuts(cx), &self.search));
        div().flex().flex_col().gap_6().child(section).child(keys)
    }
}

/// The switch for automatic checks; turning it on checks at once.
fn auto_check(this: &Entity<SettingsWindow>, on: bool) -> Switch {
    let this = this.clone();
    Switch::new("check_updates", on).on_change(move |on, _, cx| {
        let change = format!("check_updates is {on}");
        if set(&this, change, cx, |settings| settings.check_updates = on) && on {
            updates::check(false, cx);
        }
    })
}

/// What the last check found, a button that checks now, and one that opens a newer release's page.
fn updates_row(cx: &App) -> SettingsRow {
    let found = cx.global::<Updates>();
    let status: SharedString = match found {
        Updates::Unchecked => format!("TermiNai {VERSION}").into(),
        Updates::Checking => "Checking for a newer release…".into(),
        Updates::Latest => format!("TermiNai {VERSION} is the latest").into(),
        Updates::Newer { version, .. } => {
            format!("TermiNai {version} is out; this is {VERSION}").into()
        }
        Updates::Failed(why) => format!("The check failed: {why}").into(),
    };
    let page = match found {
        Updates::Newer { page, .. } => Some(page.clone()),
        _ => None,
    };
    let check = Button::new("check-updates", "Check now")
        .size(ControlSize::Sm)
        .loading(*found == Updates::Checking)
        .on_click(|_, _, cx| updates::check(false, cx));
    let open = page.map(|page| {
        Button::new("open-update", "Download")
            .primary()
            .size(ControlSize::Sm)
            .on_click(move |_, _, cx| {
                log::info!("updates: Settings opens {page}");
                cx.open_url(&page);
            })
    });
    let control = div()
        .flex()
        .items_center()
        .gap_2()
        .children(open)
        .child(check);
    SettingsRow::new(status).control(control)
}

/// The agents' hooks, and the press that installs or removes them.
fn hooks_row(
    this: &Entity<SettingsWindow>,
    state: &agents::State,
    ready: bool,
    busy: bool,
) -> SettingsRow {
    let row = SettingsRow::new("Agent hooks");
    if !ready {
        return row.description("Reading the agents' configs");
    }
    if let Some(why) = state.failed.first() {
        return row.description(why.clone());
    }
    if state.present.is_empty() {
        return row.description("No Claude Code, Codex or Hermes here");
    }
    let titles: Vec<&str> = state.present.iter().map(|agent| agent.title()).collect();
    let named = match titles.as_slice() {
        [only] => (*only).to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
        [] => unreachable!("an agent was found"),
    };
    let doing = if state.present.len() == 1 {
        "is doing"
    } else {
        "are doing"
    };
    let label = if state.reports() { "Remove" } else { "Install" };
    let press = {
        let this = this.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| toggle_hooks(&this, cx)
    };
    row.description(format!("Shows what {named} {doing} in the session's row"))
        .control(
            Button::new("agent-hooks", label)
                .size(ControlSize::Sm)
                .disabled(busy)
                .loading(busy)
                .on_click(press),
        )
}

/// Installs the agents' hooks in their configs off the main thread, or takes them out.
fn toggle_hooks(this: &Entity<SettingsWindow>, cx: &mut App) {
    if this.read(cx).hooks_busy {
        return;
    }
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(error) => {
            log::error!("settings: agent hooks: the program has no path: {error}");
            this.update(cx, |this, cx| {
                this.failed = Some(format!("agent hooks: the program has no path: {error}").into());
                cx.notify();
            });
            return;
        }
    };
    log::info!("settings: agent hooks: the button pressed");
    this.update(cx, |this, cx| {
        this.hooks_busy = true;
        cx.notify();
        this._hooks = cx.spawn(async move |this, cx| {
            let (done, fresh) = cx
                .background_spawn(async move {
                    // The fresh read decides too, so a click never installs what another took out.
                    let state = agents::state();
                    let add = !state.reports();
                    (agents::apply(&exe, &state, add), agents::state())
                })
                .await;
            this.update(cx, |this, cx| {
                this.hooks = fresh;
                this.hooks_busy = false;
                let failed: Vec<String> = done
                    .iter()
                    .filter_map(|(agent, done)| {
                        done.as_ref()
                            .err()
                            .map(|error| format!("{}: {error:#}", agent.name()))
                    })
                    .collect();
                this.failed = (!failed.is_empty()).then(|| failed.join("; ").into());
                cx.notify();
            })
            .ok();
        });
    });
}

/// Where new sessions start, as the settings keep it.
fn start_in(this: &Entity<SettingsWindow>, value: &SharedString, cx: &mut App) {
    let start = match value.as_ref() {
        "home" => StartIn::Home,
        "session" => StartIn::Session,
        "closed" => StartIn::Closed,
        "last" => StartIn::Last,
        other => unreachable!("settings: no start {other}"),
    };
    set(
        this,
        format!("new sessions start in {start:?}"),
        cx,
        |settings| settings.start_in = start,
    );
}

/// The listed commands, in order: group, name and action.
pub(crate) fn listed() -> Vec<(&'static str, &'static str, Box<dyn Action>)> {
    let mut listed = vec![
        ("Sessions", "New session", NewSession.boxed_clone()),
        ("Sessions", "Close session", CloseSession.boxed_clone()),
        ("Sessions", "Next session", NextSession.boxed_clone()),
        (
            "Sessions",
            "Previous session",
            PreviousSession.boxed_clone(),
        ),
    ];
    let places = PLACES.iter().enumerate();
    listed.extend(places.map(|(ix, name)| ("Sessions", *name, SelectSession(ix).boxed_clone())));
    listed.extend([
        ("Sessions", "Last session", LastSession.boxed_clone()),
        ("Sessions", "Next work tree", NextWorktree.boxed_clone()),
        (
            "Sessions",
            "Previous work tree",
            PreviousWorktree.boxed_clone(),
        ),
    ]);
    listed.extend(
        WORKTREES
            .iter()
            .enumerate()
            .map(|(ix, name)| ("Sessions", *name, SelectWorktree(ix).boxed_clone())),
    );
    listed.extend([
        ("Edit", "Copy", Copy.boxed_clone()),
        ("Edit", "Paste", Paste.boxed_clone()),
        ("Edit", "Select all", SelectAll.boxed_clone()),
        ("Edit", "Find", Find.boxed_clone()),
        ("View", "Previous prompt", PreviousPrompt.boxed_clone()),
        ("View", "Next prompt", NextPrompt.boxed_clone()),
        ("View", "Command palette", TogglePalette.boxed_clone()),
        ("View", "Mission Control", ToggleMission.boxed_clone()),
        ("View", "Quick terminal", ToggleQuick.boxed_clone()),
        ("View", "Toggle sessions", ToggleSessions.boxed_clone()),
        ("View", "Toggle right panel", TogglePanel.boxed_clone()),
        ("View", "Bigger", Bigger.boxed_clone()),
        ("View", "Smaller", Smaller.boxed_clone()),
        ("View", "Reset size", ResetSize.boxed_clone()),
        ("App", "Settings", OpenSettings.boxed_clone()),
        ("App", "Minimize", Minimize.boxed_clone()),
        ("App", "Quit", Quit.boxed_clone()),
    ]);
    listed
}

/// Each listed command's keys in the main window's terminal, a line per binding, from the keymap.
fn shortcuts(cx: &App) -> Vec<Shortcut> {
    let stack = [workspace::CONTEXT, input::CONTEXT]
        .map(|name| KeyContext::parse(name).expect("a context name parses"));
    let keymap = cx.key_bindings();
    let keymap = keymap.borrow();
    let mut shortcuts = Vec::new();
    for (group, name, action) in listed() {
        for binding in keymap.bindings_for_action(action.as_ref()) {
            // gpui matches a binding at any depth of the context stack.
            let applies = binding.predicate().is_none_or(|predicate| {
                (1..=stack.len()).any(|depth| predicate.eval(&stack[..depth]))
            });
            if applies {
                let strokes: Vec<String> = binding
                    .keystrokes()
                    .iter()
                    .map(|key| key.unparse())
                    .collect();
                shortcuts.push(Shortcut {
                    group: group.into(),
                    name: name.into(),
                    keys: strokes.join(" ").into(),
                });
            }
        }
    }
    shortcuts
}
