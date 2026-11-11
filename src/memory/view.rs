//! How the memory panel draws.

use ely_gpui_component::{
    buttons::{Button, ButtonVariant},
    overlays::Dialog,
    theme::ActiveTheme,
    typography::{Caption, Ellipsis},
};
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window, div,
};

use super::{Memory, Note, Source};

impl Render for Memory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors.clone();
        let radius = cx.theme().radius(ely_gpui_component::theme::Radius::Lg);
        let this = cx.entity();
        let mut rows: Vec<AnyElement> = Vec::new();
        for source in [Source::Instructions, Source::Claude] {
            let mine: Vec<&Note> = self
                .notes
                .iter()
                .filter(|note| note.source == source)
                .collect();
            if mine.is_empty() {
                continue;
            }
            rows.push(
                div()
                    .pt_1()
                    .text_xs()
                    .text_color(colors.fg_muted)
                    .child(source.title())
                    .into_any_element(),
            );
            for (ix, note) in mine.into_iter().enumerate() {
                let title = div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_sm()
                            .text_color(colors.fg)
                            .child(note.title.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(colors.fg_muted)
                            .child(Ellipsis::new(SharedString::from(
                                if note.summary.is_empty() {
                                    note.kind.clone()
                                } else {
                                    format!("{} · {}", note.kind, note.summary)
                                },
                            ))),
                    );
                rows.push(
                    div()
                        .id(("memory-row", ix))
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .rounded(radius)
                        .hover(|style| style.bg(colors.hover))
                        .on_click({
                            let note = note.clone();
                            let this = this.clone();
                            move |_, window, cx| {
                                let note = note.clone();
                                this.update(cx, |memory, cx| memory.open(&note, window, cx));
                            }
                        })
                        .child(title)
                        .into_any_element(),
                );
            }
        }
        if rows.is_empty() {
            rows.push(
                div()
                    .p_3()
                    .text_sm()
                    .text_color(colors.fg_muted)
                    .child("Nothing remembered here yet.")
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(
                div()
                    .id("memory-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(rows),
            )
            .children(self.editor_dialog(cx))
    }
}

impl Memory {
    /// The open note in a fullscreen editor, with Save and Close.
    fn editor_dialog(&self, cx: &Context<Self>) -> Option<Dialog> {
        let editor = self.open.as_ref()?;
        let note = self.editing.as_ref()?;
        let (save, dialog_close, title) = (cx.entity(), cx.entity(), note.title.clone());
        let close_button = dialog_close.clone();
        let bar = div()
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .child(
                Caption::new(note.path.display().to_string())
                    .text_color(cx.theme().colors.fg_muted),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .ml_auto()
                    .child(
                        Button::new("memory-save", "Save")
                            .variant(ButtonVariant::Primary)
                            .on_click(move |_, _, cx| {
                                save.update(cx, |memory, cx| memory.save(cx));
                            }),
                    )
                    .child(
                        Button::new("memory-close", "Close")
                            .variant(ButtonVariant::Ghost)
                            .on_click(move |_, _, cx| {
                                close_button.update(cx, |memory, cx| memory.close(cx));
                            }),
                    ),
            );
        let editor = editor.clone();
        Some(
            Dialog::new("memory-editor", title, move |_, cx| {
                dialog_close.update(cx, |memory, cx| memory.close(cx))
            })
            .fullscreen()
            .child(bar)
            .child(div().flex_1().min_h_0().size_full().child(editor)),
        )
    }
}
