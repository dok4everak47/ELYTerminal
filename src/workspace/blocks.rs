//! What a command block's menu does.

use ely_gpui_component::menus::{Menu, MenuItem};
use gpui::{ClipboardItem, Context, Focusable as _, Window};

use super::Workspace;
use crate::term::Block;

#[cfg(test)]
mod tests;

impl Workspace {
    /// The open block menu and its request, for the context menu that hosts it.
    pub(super) fn block_choices(
        &self,
        cx: &Context<Self>,
    ) -> (Option<(u64, gpui::Point<gpui::Pixels>)>, Menu) {
        let request = self.block_menu.as_ref().map(|(_, _, seq, at)| (*seq, *at));
        let menu = self
            .block_menu
            .as_ref()
            .and_then(|(session, block, _, _)| {
                let index = self.session_index(*session)?;
                Some(self.block_actions(index, *session, block, cx))
            })
            .unwrap_or_default();
        (request, menu)
    }

    /// The menu a press on `block` opens, its actions reading the sessions as they are.
    pub(super) fn block_actions(
        &self,
        index: usize,
        session: u64,
        block: &Block,
        cx: &Context<Self>,
    ) -> Menu {
        let workspace = cx.entity();
        let Some(shown) = self.sessions.get(index) else {
            return Menu::new();
        };
        let can = shown.terminal.read(cx).reads_command();
        let number = block.number;
        let ended = block.ended;
        let command = block.text.clone();
        let jump = workspace.clone();
        let mut menu = Menu::new().item(MenuItem::new("Show in Terminal").on_click(
            move |window, cx| {
                jump.update(cx, |this, cx| this.show_block(session, number, window, cx));
            },
        ));
        menu = menu.separator();
        let rerun = workspace.clone();
        let rerun_text = command.clone();
        let label = if can {
            "Rerun"
        } else {
            "Rerun · the shell is not reading a line"
        };
        menu = menu.item(
            MenuItem::new(label)
                .disabled(!can)
                .on_click(move |window, cx| {
                    let text = rerun_text.clone();
                    rerun.update(cx, |this, cx| this.rerun_block(session, &text, window, cx));
                }),
        );
        let copy = workspace.clone();
        let copy_text = command.clone();
        menu = menu.item(MenuItem::new("Copy Command").on_click(move |_, cx| {
            let text = copy_text.clone();
            copy.update(cx, |this, cx| this.copy_block(&text, cx));
        }));
        let mut agents = Menu::new();
        let mut found = false;
        for session in &self.sessions {
            let Some(agent) = session.terminal.read(cx).agent else {
                continue;
            };
            let pid = session.terminal.read(cx).pid() as usize;
            let named = session.display_title(cx);
            let title = if named.is_empty() {
                session.folder.display().to_string()
            } else {
                format!("{named} · {}", session.folder.display())
            };
            let this = workspace.clone();
            let text = command.clone();
            agents = agents.item(
                MenuItem::new(format!("{title} · {} · pid {pid}", agent.name())).on_click(
                    move |window, cx| {
                        let text = text.clone();
                        this.update(cx, |this, cx| this.ask_agent(pid, &text, ended, window, cx));
                    },
                ),
            );
            found = true;
        }
        if found {
            menu.item(MenuItem::submenu("Send to Agent", agents))
        } else {
            menu.item(MenuItem::new("Send to Agent · no agent runs").disabled(true))
        }
    }

    /// Shows the block's session, then its prompt.
    fn show_block(
        &mut self,
        session: u64,
        number: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.session_index(session) else {
            log::error!("blocks: no session {session} for block {number}");
            return;
        };
        self.select(index, window, cx);
        self.blocks.update(cx, |blocks, cx| blocks.jump(number, cx));
        window.focus(&self.sessions[index].terminal.focus_handle(cx), cx);
    }

    /// Types the block's line at its own shell's prompt.
    fn rerun_block(
        &mut self,
        session: u64,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.session_index(session) else {
            log::error!("blocks: no session {session} to rerun in");
            return;
        };
        let terminal = self.sessions[index].terminal.clone();
        if terminal.read(cx).run_command(text) {
            log::info!("blocks: runs {text:?} again");
        } else {
            log::warn!(
                "blocks: the shell of session {session} reads no line, so {text:?} is not run"
            );
        }
        window.focus(&terminal.focus_handle(cx), cx);
    }

    /// The place of the session whose terminal has this entity id.
    fn session_index(&self, session: u64) -> Option<usize> {
        self.sessions
            .iter()
            .position(|shown| shown.terminal.entity_id().as_u64() == session)
    }

    /// Copies the block's line alone.
    fn copy_block(&mut self, text: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
        log::info!("blocks: copied {text:?}");
    }

    /// Asks session `pid`'s agent about the command and the status it ended with.
    fn ask_agent(
        &mut self,
        pid: usize,
        command: &str,
        ended: Option<i32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.index_of(pid, cx) else {
            log::error!("blocks: no session {pid} to ask");
            return;
        };
        let line = question(command, ended);
        let terminal = self.sessions[index].terminal.clone();
        terminal.read(cx).send_prompt(&line);
        log::info!("blocks: asked session {pid} about {command:?}");
        self.select(index, window, cx);
    }
}

/// The line a block asks an agent to look at, one line long.
pub(super) fn question(command: &str, ended: Option<i32>) -> String {
    let command = command.replace(['\n', '\r'], " ");
    match ended {
        Some(0) => format!("The command `{command}` exited with 0. Please review what it did."),
        Some(code) => {
            format!("The command `{command}` exited with {code}. Please find out why it failed.")
        }
        None => format!("The command `{command}` ended without a status. Please look into it."),
    }
}
