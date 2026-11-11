//! How the Design window draws: the template cards and the Reset.

use ely_gpui_component::{
    buttons::{Button, ButtonVariant},
    forms::RadioCard,
    theme::ActiveTheme,
};
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div,
};

use crate::{settings::SettingsStore, themes};

/// The window's content.
pub(super) fn render(
    _: &super::DesignWindow,
    _window: &mut Window,
    cx: &mut Context<super::DesignWindow>,
) -> impl IntoElement {
    let colors = cx.theme().colors.clone();
    let this = cx.entity();
    let settings = SettingsStore::get(cx).clone();
    let chosen = settings.theme.clone();
    let cards = themes::all().iter().map(|each| {
        let id = each.id;
        let key = SharedString::from(format!("design-{id}"));
        let this = this.clone();
        RadioCard::new(key, chosen == id, each.name)
            .preview(crate::settings::window::appearance::preview(each, cx))
            .on_select(move |_, cx| {
                super::set(cx, format!("design is {id}"), move |settings| {
                    settings.theme = id.into()
                });
                this.update(cx, |_, cx| cx.notify());
            })
    });
    let reset = Button::new("design-reset", "Reset")
        .variant(ButtonVariant::Ghost)
        .disabled(super::is_standard(&settings.theme))
        .on_click({
            let this = this.clone();
            move |_, _, cx| {
                super::set(cx, "design is standard".into(), |settings| {
                    settings.theme = themes::default_id().into();
                });
                this.update(cx, |_, cx| cx.notify());
            }
        });
    let grid = div()
        .id("design-grid")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .p_1()
        .children(cards);
    div()
        .size_full()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .bg(colors.bg)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_lg().text_color(colors.fg).child("Design"))
                        .child(
                            div()
                                .text_xs()
                                .text_color(colors.fg_muted)
                                .child("A template applies as you click; every window follows."),
                        ),
                )
                .child(reset),
        )
        .child(grid)
}
