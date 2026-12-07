//! The screen a render shows: the frame the grid makes, and the read that lets it stand.

use std::rc::Rc;

use alacritty_terminal::{grid::Dimensions, term::search::Match, vte::ansi::CursorShape};
use ely_gpui_component::{
    forms::{Copy, Paste, SelectAll},
    theme::ActiveTheme,
};
use gpui::{
    Context, ExternalPaths, Hsla, IntoElement, MouseButton, ParentElement, Render, Styled, Window,
    div, prelude::*, px,
};

use super::TerminalView;
use crate::{
    settings::SettingsStore,
    term::{
        fonts::{self, look},
        frame::frame_into,
        ink::Ink,
        input::{self, Find, NextPrompt, PreviousPrompt},
        paint,
        scrollbar::{self, Span},
        zoom,
    },
    themes, wallpaper,
};

/// What a frame was read with, so a render that changes none of it keeps the frame it drew.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Read {
    ink: Ink,
    lit: Vec<(Match, Hsla)>,
    /// How far the view stands back in the history.
    offset: usize,
    lines: usize,
    selected: bool,
}

impl Read {
    /// Whether a frame this read drew still shows what `now` names, the grid untouched since.
    fn covers(&self, now: &Read, stale: bool) -> bool {
        !stale && !now.selected && self == now
    }
}

impl Render for TerminalView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::ui::apply(window, cx);
        if let Some((rows, columns)) = self.resize_to.take() {
            self.resize_window(rows, columns, window, cx);
        }
        // The settings' values render needs, copied out so cx may be borrowed mutably below.
        let settings = SettingsStore::get(cx);
        let theme = themes::active(settings, window.appearance(), cx);
        let padding = (settings.padding_x, settings.padding_y);
        let term = self.pty.term.lock();
        let ink = Ink::new(&theme, term.colors(), settings.minimum_contrast);
        let lit = self.finder.as_ref().map_or_else(Vec::new, |finder| {
            finder.lit(&term, cx.theme().colors.warning)
        });
        let read = Read {
            ink,
            lit,
            offset: term.grid().display_offset(),
            lines: term.screen_lines(),
            selected: term.selection.is_some(),
        };
        // A selection is read again every render, since a drag moves it without an event to say so.
        let same = self
            .read_with
            .as_ref()
            .is_some_and(|last| last.covers(&read, self.stale));
        // A batch of updates holds the last complete frame, mode 2026, until the program ends it.
        let shown = match (self.batching.is_some(), self.last_frame.take()) {
            (true, Some(held)) => held,
            (_, Some(held)) if same => held,
            (_, buffered) => {
                let mut frame = buffered
                    .and_then(|frame| Rc::try_unwrap(frame).ok())
                    .unwrap_or_default();
                frame_into(&term, &read.ink, &read.lit, &mut frame);
                self.stale = false;
                self.read_with = Some(read);
                Rc::new(frame)
            }
        };
        self.last_frame = Some(shown.clone());
        let blinks = term.cursor_style().blinking;
        let span = Span::of(&term);
        drop(term);
        let focused = self.focus.is_focused(window) && window.is_window_active();
        self.blinking = focused && blinks;
        if !self.blinking {
            self.shown = true;
        }
        let cursor = shown
            .cursor
            .clone()
            .and_then(|cursor| match (focused, self.shown) {
                (false, _) => Some((cursor, CursorShape::HollowBlock)),
                (true, false) => None,
                (true, true) => {
                    let shape = cursor.shape;
                    Some((cursor, shape))
                }
            });
        let root = div()
            .id(("terminal", cx.entity_id()))
            .key_context(input::CONTEXT)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
            .on_key_up(cx.listener(Self::key_up))
            .on_action(cx.listener(|view, _: &Copy, _, cx| view.copy(cx)))
            .on_action(cx.listener(|view, _: &Paste, _, cx| view.paste(cx)))
            .on_action(cx.listener(|view, _: &SelectAll, _, cx| view.select_all(cx)))
            .on_action(cx.listener(|view, _: &Find, window, cx| view.find(window, cx)))
            .on_action(
                cx.listener(|view, _: &PreviousPrompt, _, cx| view.scroll_to_prompt(true, cx)),
            )
            .on_action(cx.listener(|view, _: &NextPrompt, _, cx| view.scroll_to_prompt(false, cx)))
            .on_any_mouse_down(cx.listener(Self::mouse_down))
            .on_mouse_move(cx.listener(Self::mouse_move))
            .on_scroll_wheel(cx.listener(Self::wheel))
            .on_drop(cx.listener(|view, paths: &ExternalPaths, _, cx| view.drop_paths(paths, cx)))
            .size_full()
            .px(px(padding.0))
            .py(px(padding.1))
            // The glass grounds the theme's background; a ground the program set paints whole over a drawn image.
            .when(ink.ground, |root| {
                // Only a program's own ground asks for the image's path; an ordinary paint clones nothing.
                let (image, image_opacity, background_opacity) = {
                    let settings = SettingsStore::get(cx);
                    (
                        settings.background_image.clone(),
                        settings.background_image_opacity,
                        settings.background_opacity,
                    )
                };
                let alpha =
                    wallpaper::ground_alpha(window, cx, &image, image_opacity, background_opacity);
                root.bg(ink.bg.alpha(alpha))
            });
        let root = [MouseButton::Left, MouseButton::Middle, MouseButton::Right]
            .into_iter()
            .fold(root, |root, button| {
                root.on_mouse_up(button, cx.listener(Self::mouse_up))
                    .on_mouse_up_out(button, cx.listener(Self::mouse_up))
            });
        // The font borrows the store's strings for the call alone; the paint clones none.
        let looked = {
            let settings = SettingsStore::get(cx);
            look(
                &fonts::Face {
                    family: &settings.font_family,
                    fallbacks: &settings.font_fallbacks,
                    ligatures: settings.ligatures,
                    weight: settings.font_weight,
                    bold: settings.font_weight_bold,
                    cell_width: settings.cell_width,
                    line_height: settings.line_height,
                    points: zoom::size(cx),
                },
                &ink,
                window,
            )
        };
        let root = match looked {
            Ok(look) => {
                self.cell = (
                    f32::from(look.cell.width).round() as u16,
                    f32::from(look.cell.height).round() as u16,
                );
                let preedit = self.marked.clone();
                root.child(paint::grid(
                    cx.entity(),
                    shown,
                    cursor,
                    preedit,
                    look,
                    self.graphics.clone(),
                ))
            }
            Err(error) => {
                log::error!("terminal {}: {error:#}", self.pty.pid);
                root.text_color(ink.fg).child(format!("{error:#}"))
            }
        };
        div()
            .relative()
            .size_full()
            .child(root)
            .children(scrollbar::bar(span, window, cx))
            .children(self.paste_dialog(cx))
            .children(
                self.find_box(cx)
                    .map(|found| div().absolute().top_2().right_4().child(found)),
            )
    }
}

#[cfg(test)]
mod tests {
    use alacritty_terminal::term::color::Colors;

    use super::*;

    fn read(offset: usize, selected: bool) -> Read {
        let theme = themes::find("dracula").expect("dracula");
        Read {
            ink: Ink::new(theme, &Colors::default(), 1.0),
            lit: Vec::new(),
            offset,
            lines: 24,
            selected,
        }
    }

    #[test]
    fn a_frame_its_read_covers_reads_nothing() {
        assert!(read(0, false).covers(&read(0, false), false));
    }

    #[test]
    fn output_reads_again() {
        assert!(!read(0, false).covers(&read(0, false), true));
    }

    #[test]
    fn a_scroll_reads_again() {
        assert!(!read(0, false).covers(&read(3, false), false));
    }

    #[test]
    fn a_selection_reads_again_until_it_ends() {
        assert!(!read(0, false).covers(&read(0, true), false));
        assert!(!read(0, true).covers(&read(0, false), false));
    }

    #[test]
    fn a_new_theme_or_set_of_matches_reads_again() {
        let (mut theme, mut lit) = (read(0, false), read(0, false));
        theme.ink = Ink::new(
            themes::find("gruvbox-dark").expect("gruvbox-dark"),
            &Colors::default(),
            1.0,
        );
        lit.lit.push((
            alacritty_terminal::index::Point::new(
                alacritty_terminal::index::Line(0),
                alacritty_terminal::index::Column(0),
            )
                ..=alacritty_terminal::index::Point::new(
                    alacritty_terminal::index::Line(0),
                    alacritty_terminal::index::Column(1),
                ),
            gpui::black(),
        ));
        assert!(!read(0, false).covers(&theme, false));
        assert!(!read(0, false).covers(&lit, false));
    }
}
