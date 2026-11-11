pub(crate) use super::*;
pub(crate) use base64::engine::{Engine, general_purpose::STANDARD};

/// A two-by-two red image, RGBA: four pixels `BGRX`.
fn rgba() -> Vec<u8> {
    vec![
        0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255, 255,
    ]
}

/// A real PNG, one pixel, as `f=100` carries its own size.
const PNG: [u8; 77] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, 0x49, 0x48, 0x44, 0x52, 0, 0, 0,
    0x02, 0, 0, 0, 0x02, 0x08, 0x02, 0, 0, 0, 0xfd, 0xd4, 0x9a, 0x73, 0, 0, 0, 0x14, 0x49, 0x44,
    0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xc0, 0, 0xc2, 0x0c, 0xff, 0xff, 0xff, 0x67, 0,
    0, 0x1e, 0xef, 0x04, 0xfc, 0xa3, 0xc8, 0xb4, 0xf7, 0, 0, 0, 0, 0x49, 0x45, 0x4e, 0x44, 0xae,
    0x42, 0x60, 0x82,
];

fn apply(
    graphics: &mut Graphics,
    command: Option<Command>,
    foreground: i32,
    caret: (i32, usize),
) -> Option<Vec<u8>> {
    graphics.apply(command, foreground, caret)
}

/// The body the scanner hands `read`, after `ESC _ G` opens the APC; `G` is still in it.
fn graphics_reply(body: &str) -> String {
    reply_to(body).expect("it answers")
}

/// What the terminal answers `body` with; none when it says nothing.
fn reply_to(body: &str) -> Option<String> {
    let said = apply(&mut Graphics::default(), read(body.as_bytes()), 0, (0, 0))?;
    Some(String::from_utf8(said).expect("utf-8"))
}

/// Every image it holds; the tests read the one they built.
fn images(graphics: &Graphics) -> Vec<&Shown> {
    graphics.shown().collect()
}

/// A placement as the tests read it: image, number, line, column and the cells it named.
type At = (u32, Option<u32>, i32, usize, Option<(u16, u16)>);

/// Where it placed images itself.
fn placed(graphics: &Graphics) -> Vec<At> {
    graphics
        .placed()
        .map(|(placement, _)| {
            (
                placement.image,
                placement.number,
                placement.line,
                placement.column,
                placement.cells,
            )
        })
        .collect()
}

#[cfg(test)]
mod delete;
#[cfg(test)]
mod parse;
#[cfg(test)]
mod place;
