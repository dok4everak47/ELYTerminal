//! Settings › Appearance › Font's fallbacks: a picker per family, and the one that adds another.

use ely_gpui_component::{
    buttons::{Button, ButtonVariant, IconButton},
    forms::{FontPicker, TextInput},
    primitives::IconName,
    settings::SettingsRow,
    theme::{ActiveTheme, ControlSize},
};
use gpui::{Context, Div, Entity, SharedString, Styled, Window, div, prelude::*};

use super::{SettingsWindow, set};
use crate::settings::SettingsStore;

impl SettingsWindow {
    /// The Fallbacks row of the Font section.
    pub(super) fn fallbacks_row(&self, cx: &Context<Self>) -> SettingsRow {
        SettingsRow::new("Fallbacks").control(self.fallback_list(cx))
    }

    /// An input for each fallback picker and the one that adds a family.
    pub(crate) fn grow_fallbacks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = SettingsStore::get(cx).font_fallbacks.len() + 1;
        while self.fallbacks.len() < wanted {
            let input = cx.new(|cx| TextInput::new(window, cx));
            self.fallbacks.push(input);
        }
    }

    /// Each fallback family, a picker that replaces it and a button that removes it, then Add or the empty picker it opens.
    fn fallback_list(&self, cx: &Context<Self>) -> Div {
        let this = cx.entity();
        let families = SettingsStore::get(cx).font_fallbacks.clone();
        let width = cx.theme().prose_width();
        let row = |index: usize, picker: FontPicker, remove: IconButton| {
            let tip = if index < families.len() {
                "Remove"
            } else {
                "Cancel"
            };
            div()
                .flex()
                .items_start()
                .gap_2()
                .child(div().w(width).child(picker))
                .child(
                    remove
                        .variant(ButtonVariant::Ghost)
                        .size(ControlSize::Sm)
                        .tooltip(tip),
                )
        };
        let rows = families.iter().enumerate().map(|(index, family)| {
            let picker = FontPicker::new(keyed(&self.fallbacks[index]), &self.fallbacks[index])
                .selected(family.clone())
                .on_change(pick(&this, index));
            let remove = IconButton::new(("remove_fallback", index), IconName::X).on_click({
                let (this, family) = (this.clone(), family.clone());
                move |_, window, cx| {
                    let dropped = format!("font_fallbacks drops {family:?}");
                    let removed = set(&this, dropped, cx, |settings| {
                        settings.font_fallbacks.remove(index);
                    });
                    // Each input left keeps its own family, and none the dropped one.
                    if removed {
                        this.update(cx, |this, _| this.fallbacks.remove(index));
                        window.blur(cx);
                    }
                }
            });
            row(index, picker, remove)
        });
        let next = families.len();
        let add = if self.adding {
            let picker = FontPicker::new(keyed(&self.fallbacks[next]), &self.fallbacks[next])
                .on_change(pick(&this, next));
            let cancel = IconButton::new("cancel_fallback", IconName::X).on_click({
                let this = this.clone();
                move |_, window, cx| {
                    this.update(cx, |this, cx| this.leave_adding(cx));
                    window.blur(cx);
                }
            });
            row(next, picker, cancel)
        } else {
            let add = Button::new("add_fallback", "Add fallback")
                .icon(IconName::Plus)
                .size(ControlSize::Sm)
                .on_click({
                    let this = this.clone();
                    move |_, _, cx| {
                        this.update(cx, |this, cx| {
                            this.adding = true;
                            cx.notify();
                        })
                    }
                });
            div().child(add)
        };
        div().flex().flex_col().gap_2().children(rows).child(add)
    }

    /// Closes the empty picker, its text gone.
    fn leave_adding(&mut self, cx: &mut Context<Self>) {
        let next = SettingsStore::get(cx).font_fallbacks.len();
        if let Some(input) = self.fallbacks.get(next) {
            input.update(cx, |input, cx| input.set_text("", cx));
        }
        self.adding = false;
        cx.notify();
    }
}

/// A fallback picker's id, its input's: Ely's combobox keeps state by id and listens to the input it met first.
fn keyed(input: &Entity<TextInput>) -> (&'static str, u64) {
    ("font_fallback", input.entity_id().as_u64())
}

/// Saves the family picked at fallback `index`, past the last adds one; a refusal shows the saved family again, the list closed.
fn pick(
    this: &Entity<SettingsWindow>,
    index: usize,
) -> impl Fn(&SharedString, &mut Window, &mut gpui::App) + 'static {
    let this = this.clone();
    move |family, window, cx| {
        let family = family.to_string();
        let adds = index == SettingsStore::get(cx).font_fallbacks.len();
        let saved = set(
            &this,
            format!("font_fallbacks[{index}] is {family:?}"),
            cx,
            |settings| {
                if adds {
                    settings.font_fallbacks.push(family)
                } else {
                    settings.font_fallbacks[index] = family
                }
            },
        );
        if adds && saved {
            this.update(cx, |this, cx| {
                this.adding = false;
                cx.notify();
            });
        } else if !saved {
            let shown = SettingsStore::get(cx)
                .font_fallbacks
                .get(index)
                .cloned()
                .unwrap_or_default();
            let input = this.read(cx).fallbacks[index].clone();
            input.update(cx, |input, cx| input.set_text(shown, cx));
            window.blur(cx);
        }
    }
}
