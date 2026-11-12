//! The kitty graphics protocol: `ESC _ G <payload> ST` carries images a program draws into the grid, and a query it answers.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use gpui::RenderImage;
use image::{Frame, RgbaImage};

mod command;
pub(crate) use command::{Action, Command, Quiet, Where, read};
use command::{Header, answer};

/// What a program waits for before it draws images: `CSI 16 t`'s cell size, or `CSI > q`'s name.
pub(crate) fn reply((width, height): (u16, u16), version: bool) -> Vec<u8> {
    if version {
        b"\x1bP>|TermiNai\x1b\\".to_vec()
    } else {
        format!("\x1b[6;{height};{width}t").into_bytes()
    }
}

/// A kitty graphics image, after its data has been decoded and drawn either where a placement puts it or over the grid's placeholders that name it.
#[derive(Clone)]
pub(crate) struct Shown {
    /// The id the program named for it, which a placeholder's foreground color encodes.
    pub id: u32,
    pub image: Arc<RenderImage>,
    /// Its size in pixels, which a placement without `c=` and `r=` sizes itself by.
    pub size: (u32, u32),
}

/// Where an image stands: `a=T` and `a=p` put it at the cursor, and the grid carries it as it carries text, so it scrolls and goes into history with the line it stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Placement {
    pub image: u32,
    /// The number `p=` gave it, which a `d=p` names it by; none when the program named none.
    pub number: Option<u32>,
    /// The grid line its first row stands on, in the grid's own coordinates.
    pub line: i32,
    pub column: usize,
    /// The rows and columns of cells the program named with `r=` and `c=`; none when its own pixels decide.
    pub cells: Option<(u16, u16)>,
    /// Its size in pixels, which decides the cells when it named none.
    pub pixels: (u32, u32),
}

/// How many kitty graphics images a session keeps before it drops its oldest; a program that keeps sending would else grow the cache without bound.
const IMAGE_LIMIT: usize = 256;

/// How many bytes of decoded image a session holds before the oldest go: 256 small images fit, one 4K preview does not crowd out the rest.
const BYTE_LIMIT: usize = 64 << 20;

/// How many bytes one image's chunks may gather, and how many images may be half-sent at once: a program that never finishes one grows neither.
const CHUNK_LIMIT: usize = 32 << 20;
const CHUNKS_LIMIT: usize = 8;

/// How many placements a session keeps; the oldest goes past it, as the oldest image does.
const PLACEMENT_LIMIT: usize = 256;

/// The images a session holds, by the id a program names, and the chunks still arriving.
#[derive(Clone, Default)]
pub(crate) struct Graphics {
    images: HashMap<u32, Shown>,
    /// The ids in the order they joined, so the oldest leaves when the cache is full.
    seen: VecDeque<u32>,
    /// Chunks of an image in flight, per id.
    chunks: HashMap<u32, Vec<u8>>,
    /// The size a chunk's header named, kept until the image is built.
    sizes: HashMap<u32, (u32, u32)>,
    /// The header of the last transmission, inherited by continuation chunks.
    last: Option<Header>,
    /// Where images the terminal placed itself stand, oldest first.
    placements: Vec<Placement>,
}

impl Graphics {
    /// Applies a command, and answers the program that named an id; `foreground` is the pid yazi gives images it sends without an `i=`, and `caret` is where the cursor stands, where `a=T` shows it.
    pub fn apply(
        &mut self,
        command: Option<Command>,
        foreground: i32,
        caret: (i32, usize),
    ) -> Option<Vec<u8>> {
        match command? {
            Command::Refuse { id, quiet, why } => {
                log::warn!("terminal: kitty graphics cannot take one: {why}");
                answer(id, quiet.unwrap_or_default(), &why)
            }
            Command::Take { action, quiet } => {
                let (id, quiet, said) = self.take(action, quiet, foreground, caret)?;
                answer(id, quiet, said)
            }
        }
    }

    /// Takes one action: the id to answer under, when it is answered at all, the quiet that answer obeys, and what it says.
    fn take(
        &mut self,
        action: Action,
        asked: Option<Quiet>,
        foreground: i32,
        caret: (i32, usize),
    ) -> Option<(Option<u32>, Quiet, &'static str)> {
        let quiet = asked.unwrap_or_default();
        Some(match action {
            Action::Transmit {
                id,
                format,
                size,
                more,
                continued,
                anchor,
                spanned,
                number,
                cells,
                data,
            } => {
                // Without `i=` the terminal assigns one: yazi writes its pid mod 0x1000000 into each cell's colour.
                let assigned = (foreground as u32) % 0x1000000;
                // Only a chunk with no action letter inherits the last header; `a=T` with no `i=` is a new image of its own.
                let (span, anchored) = (spanned, anchor);
                // A continuation chunk names no q, so it keeps its transmission's; a command that starts one keeps its own.
                let quiet = asked.unwrap_or_else(|| match continued {
                    true => self.last.map_or(Quiet::No, |last| last.quiet),
                    false => Quiet::No,
                });
                let header = match id {
                    Some(id) => Header {
                        id,
                        named: Some(id),
                        format,
                        size,
                        span,
                        anchor: anchored,
                        quiet,
                    },
                    // A continuation inherits the last header whole, but for the quiet it just read: a bare `m=` block carries no action letter.
                    None if continued && self.last.is_some() => Header {
                        quiet,
                        ..self.last.expect("a header to inherit")
                    },
                    None => Header {
                        id: assigned,
                        named: None,
                        format,
                        size,
                        span,
                        anchor: anchored,
                        quiet,
                    },
                };
                self.last = Some(header);
                let Header {
                    id,
                    named,
                    format,
                    size,
                    span,
                    anchor,
                    quiet,
                } = header;
                if let Some(size) = size {
                    self.sizes.insert(id, size);
                }
                // A program that never finishes a transmission must not grow either map without bound.
                if !self.chunks.contains_key(&id) && self.chunks.len() >= CHUNKS_LIMIT {
                    log::warn!(
                        "terminal: kitty graphics holds {CHUNKS_LIMIT} half-sent images; {id} is refused"
                    );
                    self.sizes.remove(&id);
                    return Some((named, quiet, "EINVAL: too many images half sent"));
                }
                let buffer = self.chunks.entry(id).or_default();
                if buffer.len() + data.len() > CHUNK_LIMIT {
                    log::warn!(
                        "terminal: kitty graphics image {id} passes {CHUNK_LIMIT} bytes; it is dropped"
                    );
                    self.chunks.remove(&id);
                    self.sizes.remove(&id);
                    return Some((named, quiet, "EINVAL: the image is too large"));
                }
                buffer.extend_from_slice(&data);
                if more {
                    return None;
                }
                let pixels = self.chunks.remove(&id).unwrap_or_default();
                let size = self.sizes.remove(&id);
                if pixels.is_empty() {
                    return Some((named, quiet, "EINVAL: image data incomplete"));
                }
                let Some(image) = image(&pixels, format, size) else {
                    log::warn!("terminal: kitty graphics image {id} is no {format} pixels");
                    return Some((named, quiet, "EINVAL: the data is no image"));
                };
                let size = image.size(0);
                let size = (size.width.0 as u32, size.height.0 as u32);
                self.images.insert(
                    id,
                    Shown {
                        id,
                        image: Arc::new(image),
                        size,
                    },
                );
                self.push(id);
                // A virtual placement waits for the grid's own placeholders; any other `a=T` stands where the cursor does.
                if anchor && span.is_none() {
                    self.place(id, number, caret, cells, size);
                }
                log::debug!(
                    "terminal: kitty graphics image {id} holds {} pixels, {} by {} worth",
                    pixels.len(),
                    size.0,
                    size.1
                );
                (named, quiet, "OK")
            }
            Action::Place { id, number, cells } => match id {
                Some(id) => match self.images.get(&id) {
                    Some(shown) => {
                        let size = shown.size;
                        self.place(id, number, caret, cells, size);
                        (Some(id), quiet, "OK")
                    }
                    None => {
                        log::debug!("terminal: kitty graphics places image {id} it never got");
                        (Some(id), quiet, "ENOENT: image not found")
                    }
                },
                None => (None, quiet, "EINVAL: image ID required"),
            },
            Action::Delete { at, data } => {
                log::debug!(
                    "terminal: it holds {} images and {} placements before this drop",
                    self.count(),
                    self.placements.len()
                );
                let id = self.delete(at, data, caret);
                (id, quiet, "OK")
            }
            Action::Query { id } => (id, quiet, "OK"),
        })
    }

    /// Puts `image` where the cursor stands, over `cells` cells or over as many as its own pixels take.
    fn place(
        &mut self,
        image: u32,
        number: Option<u32>,
        at: (i32, usize),
        cells: Option<(u16, u16)>,
        pixels: (u32, u32),
    ) {
        log::debug!(
            "terminal: kitty graphics places image {image} on line {} column {}{}",
            at.0,
            at.1,
            match cells {
                Some((rows, columns)) => format!(" over {rows} by {columns} cells"),
                None => format!(" over its own {} by {} pixels", pixels.0, pixels.1),
            }
        );
        self.placements.push(Placement {
            image,
            number,
            line: at.0,
            column: at.1,
            cells,
            pixels,
        });
        if self.placements.len() > PLACEMENT_LIMIT {
            let old = self.placements.remove(0);
            log::debug!(
                "terminal: kitty graphics dropped the oldest placement of image {} at the limit",
                old.image
            );
        }
    }

    /// Takes what a delete names, and says the image it answers under; `data` takes the images themselves.
    fn delete(&mut self, at: Where, data: bool, caret: (i32, usize)) -> Option<u32> {
        let (line, column) = caret;
        let covers = |placement: &Placement| {
            // A cell is a cell: what the program named, or what its pixels take of the cells it stood in.
            let cells = placement.cells.unwrap_or((1, 1));
            let rows = i32::from(cells.0);
            let columns = cells.1 as usize;
            (placement.line..placement.line + rows).contains(&line)
                && (placement.column..placement.column + columns).contains(&column)
        };
        let (kept, gone): (Vec<Placement>, Vec<Placement>) = match at {
            Where::All => (Vec::new(), std::mem::take(&mut self.placements)),
            Where::Image(id) => std::mem::take(&mut self.placements)
                .into_iter()
                .partition(|placement| placement.image != id),
            Where::Placement { number, image } => std::mem::take(&mut self.placements)
                .into_iter()
                .partition(|placement| {
                    placement.number != Some(number)
                        || image.is_some_and(|image| placement.image != image)
                }),
            Where::Cursor => std::mem::take(&mut self.placements)
                .into_iter()
                .partition(|placement| !covers(placement)),
        };
        self.placements = kept;
        let mut images: Vec<u32> = gone.iter().map(|placement| placement.image).collect();
        images.sort_unstable();
        images.dedup();
        match (at, data) {
            // `d=A` takes every image, with or without a placement to its name.
            (Where::All, true) => self.reset(),
            (Where::Image(id), true) => self.drop_image(id),
            (_, true) => {
                for image in &images {
                    self.drop_image(*image);
                }
            }
            (_, false) => {}
        }
        log::debug!(
            "terminal: kitty graphics deleted {} placements{}",
            gone.len(),
            if data { ", their images too" } else { "" }
        );
        match at {
            Where::Image(id) => Some(id),
            Where::Placement { number, .. } => gone
                .iter()
                .find(|placement| placement.number == Some(number))
                .map(|placement| placement.image),
            _ => None,
        }
    }

    /// Drops one image, and every placement it stood in.
    fn drop_image(&mut self, id: u32) {
        self.images.remove(&id);
        self.chunks.remove(&id);
        self.sizes.remove(&id);
        self.seen.retain(|seen| *seen != id);
        self.placements.retain(|placement| placement.image != id);
    }

    /// Notes `id` as the newest image and drops the oldest past a limit, by count or by the bytes the images hold.
    fn push(&mut self, id: u32) {
        self.seen.retain(|seen| *seen != id);
        self.seen.push_back(id);
        while self.images.len() > IMAGE_LIMIT || self.bytes() > BYTE_LIMIT {
            let Some(old) = self.seen.pop_front() else {
                break;
            };
            if old == id {
                self.seen.push_back(old);
                break;
            }
            self.images.remove(&old);
            self.chunks.remove(&old);
            self.placements.retain(|placement| placement.image != old);
            log::debug!(
                "terminal: kitty graphics dropped oldest image {old} at {} bytes",
                self.bytes()
            );
        }
    }

    /// The bytes the images it holds take: their pixels, four to a pixel.
    fn bytes(&self) -> usize {
        self.images
            .values()
            .map(|shown| shown.size.0 as usize * shown.size.1 as usize * 4)
            .sum()
    }

    /// How many images it holds, for the log.
    pub fn count(&self) -> usize {
        self.images.len()
    }

    /// The images waiting to be drawn, for the placeholders that name them.
    pub fn shown(&self) -> impl Iterator<Item = &Shown> {
        self.images.values()
    }

    /// The placements the terminal made, each with the image it shows.
    pub fn placed(&self) -> impl Iterator<Item = (&Placement, &Shown)> {
        self.placements
            .iter()
            .filter_map(|placement| Some((placement, self.images.get(&placement.image)?)))
    }

    /// Drops every image, for a full reset or the view's close.
    pub fn reset(&mut self) {
        self.images.clear();
        self.chunks.clear();
        self.sizes.clear();
        self.seen.clear();
        self.placements.clear();
        self.last = None;
    }
}

/// For raw formats `size` is the `s`/`v` the header named; without it the pixels must be square.
fn image(pixels: &[u8], format: u8, size: Option<(u32, u32)>) -> Option<RenderImage> {
    // Raw pixels: the size from the header, or square when the sender named none.
    let square = |bytes: &[u8]| {
        let count = (bytes.len() / 4) as u32;
        let side = count.isqrt();
        (side != 0 && side * side == count).then_some((side, side))
    };
    match format {
        100 => {
            let decoded = image::load_from_memory(pixels).ok()?;
            Some(RenderImage::new(vec![Frame::new(decoded.into_rgba8())]))
        }
        32 => {
            let bytes = pixels
                .chunks_exact(4)
                .flat_map(|pixel| [pixel[2], pixel[1], pixel[0], pixel[3]])
                .collect::<Vec<_>>();
            let (width, height) = size.or_else(|| square(&bytes))?;
            Some(RenderImage::new(vec![Frame::new(RgbaImage::from_raw(
                width, height, bytes,
            )?)]))
        }
        24 => {
            let bytes = pixels
                .chunks_exact(3)
                .flat_map(|pixel| [pixel[2], pixel[1], pixel[0], 255])
                .collect::<Vec<_>>();
            let (width, height) = size.or_else(|| square(&bytes))?;
            Some(RenderImage::new(vec![Frame::new(RgbaImage::from_raw(
                width, height, bytes,
            )?)]))
        }
        _ => {
            log::warn!("terminal: kitty graphics format {format} is not taken");
            None
        }
    }
}

#[cfg(test)]
mod tests;
