use gpui::{AnyElement, App, Entity, div, prelude::*};

use ely_gpui_component::{
    buttons::{Button, ButtonVariant},
    theme::ControlSize,
    typography::Caption,
};

use crate::{
    term::{
        TerminalView,
        consent::{self, Answer},
    },
    workspace::Workspace,
};

use super::plain;

/// The permission a session waits on, with the buttons that answer it; none while it waits on nothing.
pub(super) fn prompt(
    workspace: &Entity<Workspace>,
    index: usize,
    terminal: &Entity<TerminalView>,
    cx: &App,
) -> Option<AnyElement> {
    let view = terminal.read(cx);
    let pid = view.pid() as usize;
    let record = consent::blocked(view.records())?;
    let said = record
        .msg
        .as_deref()
        .or(record.title.as_deref())
        .map_or_else(|| "The program asks to run something.".to_string(), plain);
    let answer = |answer: Answer, label: &'static str, variant: ButtonVariant| {
        let (terminal, workspace) = (terminal.clone(), workspace.clone());
        Button::new((label, pid), label)
            .variant(variant)
            .size(ControlSize::Sm)
            .on_click(move |_, window, cx| {
                let answered = terminal.update(cx, |view, cx| view.consent(answer, cx));
                if !answered {
                    workspace.update(cx, |this, cx| this.select(index, window, cx));
                }
            })
    };
    Some(
        div()
            .flex()
            .flex_col()
            .gap_1()
            .px_3()
            .pb_2()
            .child(Caption::new(said))
            .child(
                div()
                    .flex()
                    .gap_1()
                    .child(answer(Answer::Allow, "Allow", ButtonVariant::Primary))
                    .child(answer(Answer::Deny, "Deny", ButtonVariant::Ghost)),
            )
            .into_any_element(),
    )
}
