use alacritty_terminal::{
    term::color::Colors,
    vte::ansi::{Color, NamedColor, Rgb},
};
use gpui::{Hsla, Rgba};

use crate::themes::TerminalTheme;

/// The colors a terminal paints with: its theme, under any a program set by OSC 4, 10, 11 or 12.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    pub ansi: [Hsla; 16],
    pub fg: Hsla,
    pub bg: Hsla,
    /// Whether a program set the ground, even to the theme's own color.
    pub ground: bool,
    pub cursor: Hsla,
    pub cursor_text: Hsla,
    pub selection: Hsla,
    /// None keeps each cell's own color.
    pub selection_text: Option<Hsla>,
    /// The least contrast the text keeps against its ground, as WCAG counts it; 1 keeps every color.
    pub contrast: f32,
}

impl Ink {
    pub fn new(theme: &TerminalTheme, set: &Colors, contrast: f32) -> Self {
        let named = |name: NamedColor| set[name].map(hsla);
        let mut ansi = theme.ansi;
        for (index, color) in ansi.iter_mut().enumerate() {
            if let Some(spec) = set[index] {
                *color = hsla(spec);
            }
        }
        Self {
            ansi,
            fg: named(NamedColor::Foreground).unwrap_or(theme.foreground),
            bg: named(NamedColor::Background).unwrap_or(theme.background),
            ground: set[NamedColor::Background].is_some(),
            cursor: named(NamedColor::Cursor).unwrap_or(theme.cursor),
            cursor_text: theme.cursor_text,
            selection: theme.selection_background,
            selection_text: theme.selection_foreground,
            contrast,
        }
    }

    pub fn resolve(&self, color: Color, set: &Colors) -> Hsla {
        match color {
            Color::Spec(spec) => hsla(spec),
            Color::Indexed(index) => self.indexed(index.into(), set),
            Color::Named(name) => self.named(name),
        }
    }

    fn named(&self, name: NamedColor) -> Hsla {
        match name {
            NamedColor::Foreground | NamedColor::BrightForeground => self.fg,
            NamedColor::Background => self.bg,
            NamedColor::Cursor => self.cursor,
            NamedColor::DimForeground => self.fg.opacity(DIM),
            dim if (NamedColor::DimBlack as usize..=NamedColor::DimWhite as usize)
                .contains(&(dim as usize)) =>
            {
                self.named(dim.to_bright()).opacity(DIM)
            }
            ansi => self.ansi[ansi as usize],
        }
    }

    fn indexed(&self, index: usize, set: &Colors) -> Hsla {
        if let Some(spec) = set[index] {
            return hsla(spec);
        }
        match index {
            0..16 => self.ansi[index],
            16..232 => {
                let step = |level: usize| if level == 0 { 0 } else { 55 + 40 * level as u8 };
                let cube = index - 16;
                hsla(Rgb {
                    r: step(cube / 36),
                    g: step(cube / 6 % 6),
                    b: step(cube % 6),
                })
            }
            _ => {
                let gray = 8 + 10 * (index - 232) as u8;
                hsla(Rgb {
                    r: gray,
                    g: gray,
                    b: gray,
                })
            }
        }
    }

    /// Color `index` as an answer to a program's query: 0–255, then 256 text, 257 ground, 258 cursor.
    pub fn query(&self, index: usize, set: &Colors) -> Rgb {
        let color = match index {
            256 => self.fg,
            257 => self.bg,
            258 => self.cursor,
            index => self.indexed(index.min(255), set),
        };
        let rgba = color.to_rgb();
        let byte = |channel: f32| (channel * 255.0).round() as u8;
        Rgb {
            r: byte(rgba.r),
            g: byte(rgba.g),
            b: byte(rgba.b),
        }
    }
}

/// How much of the text color dim text keeps.
pub const DIM: f32 = 0.66;

/// `text` moved in lightness until it stands `least` against `ground`, as WCAG counts contrast.
pub fn at_least(text: Hsla, ground: Hsla, least: f32) -> Hsla {
    if least <= 1.0 {
        return text;
    }
    let below = Rgba::from(ground);
    let shown = over(Rgba::from(text), below);
    if ratio(&shown, &below) >= least {
        return text;
    }
    let mut hsl = Hsla::from(shown);
    hsl.a = 1.0;
    let lighter = luminance(&below) < 0.5;
    let (mut good, mut bad) = if lighter { (1.0, hsl.l) } else { (0.0, hsl.l) };
    if ratio(&Rgba::from(Hsla { l: good, ..hsl }), &below) < least {
        return Hsla { l: good, ..hsl };
    }
    for _ in 0..12 {
        let mid = (good + bad) / 2.0;
        if ratio(&Rgba::from(Hsla { l: mid, ..hsl }), &below) >= least {
            good = mid;
        } else {
            bad = mid;
        }
    }
    Hsla { l: good, ..hsl }
}

/// `top` painted over `below`, which an opaque ground leaves whole.
fn over(top: Rgba, below: Rgba) -> Rgba {
    let a = top.a;
    Rgba {
        r: top.r * a + below.r * (1.0 - a),
        g: top.g * a + below.g * (1.0 - a),
        b: top.b * a + below.b * (1.0 - a),
        a: 1.0,
    }
}

/// A color's relative luminance, as WCAG counts it.
fn luminance(color: &Rgba) -> f32 {
    let channel = |value: f32| {
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b)
}

/// The contrast of `a` and `b`, from 1 to 21.
fn ratio(a: &Rgba, b: &Rgba) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn hsla(spec: Rgb) -> Hsla {
    let channel = |value: u8| f32::from(value) / 255.0;
    Rgba {
        r: channel(spec.r),
        g: channel(spec.g),
        b: channel(spec.b),
        a: 1.0,
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::themes;

    fn ink(set: &Colors) -> Ink {
        Ink::new(themes::find("catppuccin-mocha").expect("mocha"), set, 1.0)
    }

    #[test]
    fn indexed_colors_follow_the_xterm_cube_and_ramp() {
        let set = Colors::default();
        let ink = ink(&set);
        assert_eq!(ink.query(196, &set), Rgb { r: 255, g: 0, b: 0 });
        assert_eq!(ink.query(16, &set), Rgb { r: 0, g: 0, b: 0 });
        assert_eq!(
            ink.query(244, &set),
            Rgb {
                r: 128,
                g: 128,
                b: 128
            }
        );
        assert_eq!(
            ink.query(1, &set),
            Rgb {
                r: 0xf3,
                g: 0x8b,
                b: 0xa8
            },
            "the theme's red"
        );
        assert_eq!(
            ink.query(257, &set),
            Rgb {
                r: 0x1e,
                g: 0x1e,
                b: 0x2e
            }
        );
    }

    #[test]
    fn a_color_the_program_set_wins() {
        let mut set = Colors::default();
        set[1] = Some(Rgb { r: 1, g: 2, b: 3 });
        set[NamedColor::Background] = Some(Rgb { r: 9, g: 9, b: 9 });
        let ink = ink(&set);
        assert_eq!(
            ink.resolve(Color::Named(NamedColor::Red), &set),
            hsla(Rgb { r: 1, g: 2, b: 3 })
        );
        assert_eq!(ink.bg, hsla(Rgb { r: 9, g: 9, b: 9 }));
        assert!(ink.ground, "a program's ground is its own");
        assert_eq!(
            ink.resolve(Color::Named(NamedColor::DimRed), &set),
            ink.ansi[1].opacity(DIM)
        );
    }

    #[test]
    fn a_ground_the_program_set_counts_even_at_the_theme_color() {
        let plain = ink(&Colors::default());
        assert!(!plain.ground, "the theme grounds the terminal");
        let mut set = Colors::default();
        set[NamedColor::Background] = Some(Rgb {
            r: 0x1e,
            g: 0x1e,
            b: 0x2e,
        });
        let own = ink(&set);
        assert!(own.ground, "the program grounds the terminal");
        assert_eq!(own.bg, plain.bg, "the theme's own color, yet a ground");
    }

    #[test]
    fn text_under_the_least_lightens_until_it_stands() {
        let ground = Hsla {
            h: 0.6,
            s: 0.2,
            l: 0.08,
            a: 1.0,
        };
        let text = Hsla {
            h: 0.6,
            s: 0.2,
            l: 0.12,
            a: 1.0,
        };
        let fixed = at_least(text, ground, 4.5);
        let ratio = ratio(&Rgba::from(fixed), &Rgba::from(ground));
        assert!(ratio >= 4.5, "4.5 asked, {ratio} stands");
        assert!(fixed.l > text.l, "it lightens over a dark ground");
    }

    #[test]
    fn text_over_the_least_stays_as_it_is() {
        let ground = Hsla {
            h: 0.0,
            s: 0.0,
            l: 0.0,
            a: 1.0,
        };
        let text = Hsla {
            h: 0.0,
            s: 0.0,
            l: 1.0,
            a: 1.0,
        };
        assert_eq!(at_least(text, ground, 4.5), text);
        assert_eq!(at_least(text, ground, 1.0), text, "1 asks for nothing");
    }

    #[test]
    fn text_on_a_light_ground_darkens() {
        let ground = Hsla {
            h: 0.0,
            s: 0.0,
            l: 0.97,
            a: 1.0,
        };
        let text = Hsla {
            h: 0.1,
            s: 0.8,
            l: 0.8,
            a: 1.0,
        };
        let fixed = at_least(text, ground, 7.0);
        assert!(fixed.l < text.l, "it darkens over a light ground");
        assert!(ratio(&Rgba::from(fixed), &Rgba::from(ground)) >= 7.0);
    }

    #[test]
    fn a_least_that_no_lightness_reaches_stands_at_white() {
        let ground = Hsla {
            h: 0.0,
            s: 0.0,
            l: 0.46,
            a: 1.0,
        };
        let text = Hsla {
            h: 0.0,
            s: 0.0,
            l: 0.5,
            a: 1.0,
        };
        assert_eq!(at_least(text, ground, 21.0).l, 1.0);
    }
}
