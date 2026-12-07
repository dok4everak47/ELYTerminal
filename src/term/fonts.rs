//! The terminal's font, cell and metrics.

use gpui::{
    Font, FontFallbacks, FontFeatures, FontId, FontStyle, FontWeight, Hsla, Pixels, Size,
    TextSystem, Window, px, size,
};

use super::ink::Ink;

/// The bundled Nerd Font that draws icons any font lacks; gpui loads no font without an `m`.
pub const ICONS: &str = "JetBrainsMono Nerd Font Mono";

/// What a look is measured from: the family the settings name, its faces, its cell and its ink.
pub struct Face<'a> {
    pub family: &'a str,
    pub fallbacks: &'a [String],
    pub ligatures: bool,
    /// CSS's weight steps: 400 regular, 700 bold.
    pub weight: f32,
    pub bold: f32,
    /// The cell's width beside the font's own advance.
    pub cell_width: f32,
    pub line_height: f32,
    pub points: f32,
}

/// How the grid paints: font, cell, metrics and the cursor's colors.
#[derive(Clone)]
pub struct Look {
    pub font: Font,
    /// The weight bold text takes.
    pub bold: FontWeight,
    pub font_id: FontId,
    /// Draws icons the font lacks.
    pub icons: Font,
    pub size: Pixels,
    pub cell: Size<Pixels>,
    /// From a cell's top to the text's baseline.
    pub baseline: Pixels,
    pub descent: Pixels,
    pub rule: Pixels,
    pub cursor: Hsla,
    pub cursor_text: Hsla,
    /// The terminal's own text and ground, for text an input method composes.
    pub fg: Hsla,
    pub bg: Hsla,
}

/// The bundled code font, the default.
pub const MONO: &str = "JetBrains Mono";

/// `font` as gpui loads it; gpui falls back to another font without a word, and loads none without an `m`.
pub fn load_font(font: &Font, system: &TextSystem) -> anyhow::Result<FontId> {
    let id = system.resolve_font(font);
    let loaded = system.get_font_for_id(id);
    anyhow::ensure!(
        loaded.is_some_and(|loaded| loaded.family == font.family),
        "the terminal cannot load {:?}",
        font.family
    );
    Ok(id)
}

/// Font, cell and metrics at `points` on this window.
pub fn look(face: &Face, ink: &Ink, window: &Window) -> anyhow::Result<Look> {
    let font = Font {
        family: face.family.into(),
        features: if face.ligatures {
            FontFeatures::default()
        } else {
            FontFeatures::disable_ligatures()
        },
        fallbacks: (!face.fallbacks.is_empty())
            .then(|| FontFallbacks::from_fonts(face.fallbacks.to_vec())),
        weight: FontWeight::from(face.weight),
        style: FontStyle::Normal,
    };
    let text = px(face.points);
    let system = window.text_system();
    let id = load_font(&font, system)?;
    let advance = system
        .advance(id, text, 'M')
        .map_err(|error| anyhow::anyhow!("{} cannot measure M: {error}", face.family))?;
    let scale = window.scale_factor();
    let snap = |length: Pixels| px((f32::from(length) * scale).round() / scale);
    let width = px(f32::from(advance.width) * face.cell_width);
    let cell = size(snap(width).max(px(1.)), snap(text * face.line_height));
    let (ascent, descent) = (system.ascent(id, text), system.descent(id, text).abs());
    let icons = Font {
        family: ICONS.into(),
        features: FontFeatures::default(),
        ..font.clone()
    };
    Ok(Look {
        font_id: id,
        bold: FontWeight::from(face.bold),
        icons,
        baseline: (cell.height - ascent - descent) / 2. + ascent,
        descent,
        rule: snap((text / 14.).max(px(1.))),
        size: text,
        cell,
        font,
        cursor: ink.cursor,
        cursor_text: ink.cursor_text,
        fg: ink.fg,
        bg: ink.bg,
    })
}
