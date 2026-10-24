//! Settings › Appearance › Window's Background image row: the path with Browse, and Restore default.

use ely_gpui_component::{
    buttons::{Button, ButtonVariant},
    feedback::InlineMessage,
    forms::PathInput,
    primitives::Severity,
    settings::SettingsRow,
    theme::{ActiveTheme, ControlSize},
};
use gpui::{App, Context, Entity, ParentElement, Styled, Window, div};

use super::{SettingsWindow, set};
use crate::settings::{Settings, SettingsStore};

impl SettingsWindow {
    /// The path field with Browse, a refusal under it, and the press that puts the row back.
    pub(super) fn image_row(&self, cx: &Context<Self>) -> SettingsRow {
        let settings = SettingsStore::get(cx);
        let field = div()
            .w(cx.theme().prose_width())
            .flex()
            .flex_col()
            .gap_1()
            .child(PathInput::new("settings-background-image", &self.image))
            .children(
                (self.image_refused.clone()).map(|why| InlineMessage::new(Severity::Danger, why)),
            );
        // A draft the keeper refused is something to put back too, though the image stands where it should.
        let same = settings.background_is_default() && self.image.read(cx).is_empty();
        let restore = Button::new("restore_background_image", "Restore default")
            .size(ControlSize::Sm)
            .variant(ButtonVariant::Ghost)
            .disabled(same)
            .on_click({
                let this = cx.entity();
                move |_, window, cx| restore(&this, window, cx)
            });
        SettingsRow::new("Background image").control(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(field)
                .child(restore),
        )
    }
}

/// Saves the background image's defaults, then empties the field, which does not follow the store.
fn restore(this: &Entity<SettingsWindow>, _: &mut Window, cx: &mut App) {
    let saved = set(
        this,
        "the background image came back to its defaults".into(),
        cx,
        Settings::restore_background,
    );
    if !saved {
        return;
    }
    let input = this.read(cx).image.clone();
    input.update(cx, |input, cx| input.set_text("", cx));
}
