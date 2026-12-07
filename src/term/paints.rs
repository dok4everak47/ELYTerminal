//! The style a screen's cells paint with, off the one the cell before it painted.

use alacritty_terminal::{
    term::{
        cell::{Cell, Flags},
        color::Colors,
    },
    vte::ansi::Color,
};

use super::{
    frame::{Style, Underline},
    ink::{DIM, Ink, at_least},
};

/// What a cell's paints come to: the colors and flags it reads, and the style they make.
#[derive(Clone, Copy)]
struct Paint {
    key: (Color, Color, Flags, Option<Color>),
    style: Style,
}

/// A frame's styles: two cells' worth, since a run of them and its spacers alternate.
pub struct Paints {
    ink: Ink,
    set: Colors,
    store: [Option<Paint>; 2],
    recent: u8,
}

impl Paints {
    pub fn new(ink: &Ink, set: &Colors) -> Self {
        Self {
            ink: *ink,
            set: *set,
            store: [None; 2],
            recent: 0,
        }
    }

    /// `cell`'s style, off a style a cell near it painted: a truecolor cell resolves as cheap as a hit.
    #[inline]
    pub fn of(&mut self, cell: &Cell) -> Style {
        if matches!(cell.fg, Color::Spec(_)) || matches!(cell.bg, Color::Spec(_)) {
            return self.paint(cell);
        }
        let key = (cell.fg, cell.bg, cell.flags, cell.underline_color());
        if let Some(last) = self.store[self.recent as usize]
            && last.key == key
        {
            return last.style;
        }
        let older = (self.recent ^ 1) as usize;
        if let Some(last) = self.store[older]
            && last.key == key
        {
            self.recent ^= 1;
            return last.style;
        }
        let style = self.paint(cell);
        self.store[older] = Some(Paint { key, style });
        self.recent ^= 1;
        style
    }

    /// The style of a cell, its colors resolved: the work one style costs a frame.
    #[inline]
    fn paint(&self, cell: &Cell) -> Style {
        let flags = cell.flags;
        let (mut fg, mut bg) = (
            self.ink.resolve(cell.fg, &self.set),
            self.ink.resolve(cell.bg, &self.set),
        );
        if flags.contains(Flags::INVERSE) {
            std::mem::swap(&mut fg, &mut bg);
        }
        if flags.contains(Flags::DIM) {
            fg = fg.opacity(DIM);
        }
        if self.ink.contrast > 1.0 && !flags.contains(Flags::HIDDEN) {
            fg = at_least(fg, bg, self.ink.contrast);
        }
        let hidden = flags.contains(Flags::HIDDEN);
        if hidden {
            fg = bg;
        }
        let underline = if hidden {
            Underline::None
        } else if flags.contains(Flags::DOUBLE_UNDERLINE) {
            Underline::Double
        } else if flags.contains(Flags::UNDERCURL) {
            Underline::Curly
        } else if flags.contains(Flags::DOTTED_UNDERLINE) {
            Underline::Dotted
        } else if flags.contains(Flags::DASHED_UNDERLINE) {
            Underline::Dashed
        } else if flags.contains(Flags::UNDERLINE) {
            Underline::Single
        } else {
            Underline::None
        };
        Style {
            fg,
            bg: (bg != self.ink.bg).then_some(bg),
            bold: flags.contains(Flags::BOLD),
            italic: flags.contains(Flags::ITALIC),
            underline,
            underline_color: cell
                .underline_color()
                .map_or(fg, |color| self.ink.resolve(color, &self.set)),
            strike: flags.contains(Flags::STRIKEOUT) && !hidden,
        }
    }
}
