//! The kitty graphics protocol: `ESC _ G <payload> ST` carries images a program draws into the grid, and a query it answers.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use base64::engine::{Engine, general_purpose::STANDARD};
use gpui::RenderImage;
use image::{Frame, RgbaImage};

/// What a program waits for before it draws images: `CSI 16 t`'s cell size, or `CSI > q`'s name.
pub(crate) fn reply((width, height): (u16, u16), version: bool) -> Vec<u8> {
    if version {
        b"\x1bP>|ELYTerminal\x1b\\".to_vec()
    } else {
        format!("\x1b[6;{height};{width}t").into_bytes()
    }
}

/// A kitty graphics action a program asked for.
#[derive(Debug)]
pub(crate) enum Action {
    /// The id is none on a continuation chunk, which inherits the last transmission's header.
    Transmit {
        id: Option<u32>,
        format: u8,
        /// The image's size in pixels, from `s=` and `v=`; none when the format carries it.
        size: Option<(u32, u32)>,
        more: bool,
        /// True when no action letter came, so this is a continuation of the last transmission.
        continued: bool,
        /// `a=T` displays the image where the cursor stands, `z=-1` behind the text.
        anchor: bool,
        /// `U=1` makes a virtual placement: `r=` rows and `c=` columns of placeholders name its cells.
        spanned: Option<(u16, u16)>,
        data: Vec<u8>,
    },
    /// Place an image already sent into cells, by its id; the cells are the program's to write.
    Place { id: Option<u32> },
    /// Delete images: `all` is every one, else the id named.
    Delete { id: Option<u32>, all: bool },
    /// Ask whether the protocol is supported; answered with `OK`.
    Query { id: Option<u32> },
}

/// Reads an action out of a scanned APC body; none for one the terminal takes no part in.
pub(crate) fn read(body: &[u8]) -> Option<Action> {
    // The kitty graphics introducer `G` (0x47) starts the APC body; the fields follow it.
    let body = body.strip_prefix(b"G").unwrap_or(body);
    let text = String::from_utf8_lossy(body);
    let (meta, data) = match text.split_once(';') {
        Some((meta, data)) => (meta, data),
        None => (text.as_ref(), ""),
    };
    let field = |name: &str| {
        meta.split(',')
            .find_map(|field| field.strip_prefix(name).map(|value| value.parse::<u32>()))
            .and_then(Result::ok)
    };
    // `a` is a letter, or omitted: an omitted action is a continuation of the last transmission.
    let action = meta
        .split(',')
        .find_map(|field| field.strip_prefix("a="))
        .map(|value| value.trim());
    let id = field("i=");
    match action {
        // An omitted action is a continuation chunk, whose fields arrive on the first alone.
        None | Some("T") | Some("t") => {
            let format = field("f=").unwrap_or(32) as u8;
            let more = field("m=").unwrap_or(0) != 0;
            // Raw formats name the size once; `s` is width, `v` height.
            let size = match (field("s="), field("v=")) {
                (Some(width), Some(height)) if width != 0 && height != 0 => Some((width, height)),
                _ => None,
            };
            let bytes = decode(data);
            if bytes.is_none() {
                log::warn!("pty: a kitty graphics chunk is no base64");
            }
            // `T` displays the image where the cursor stands; no action letter is a continuation.
            let anchor = matches!(action, None | Some("T") | Some("t"));
            let spanned = (field("U=") == Some(1)).then(|| {
                (
                    field("r=").unwrap_or(0) as u16,
                    field("c=").unwrap_or(0) as u16,
                )
            });
            Some(Action::Transmit {
                id,
                format,
                size,
                more,
                continued: action.is_none(),
                anchor,
                spanned,
                data: bytes.unwrap_or_default(),
            })
        }
        Some("p") => id.map(|id| Action::Place { id: Some(id) }),
        Some("d") => Some(Action::Delete {
            // `d` names the image to drop; without it the terminal drops every image.
            id: field("d="),
            all: field("d=").is_none(),
        }),
        Some("q") => id.map(|id| Action::Query { id: Some(id) }),
        Some(action) => {
            log::debug!("pty: kitty graphics action {action} is not taken");
            None
        }
    }
}

/// Decodes a chunk's base64, or none where it fails.
fn decode(data: &str) -> Option<Vec<u8>> {
    STANDARD.decode(data.trim_end()).ok()
}

/// A transmission's header, kept so continuation chunks may inherit it.
#[derive(Clone, Copy)]
struct Header {
    id: u32,
    format: u8,
    size: Option<(u32, u32)>,
    /// `U=1`'s rows and columns, when the transmission is a virtual placement.
    span: Option<(u16, u16)>,
    /// `a=T` or `a=t`, which anchors the image where the cursor stands.
    anchor: bool,
}

/// An image shown: where it stands, and how many cells it covers when the program names it.
/// A kitty graphics image, after its data has been decoded from base64 and drawn once over the grid's placeholders that reference it.
#[derive(Clone)]
pub(crate) struct Shown {
    /// The id the program named for it, which a placeholder's foreground color encodes.
    pub id: u32,
    #[allow(dead_code)]
    pub cell: (usize, usize),
    #[allow(dead_code)]
    pub span: (u16, u16),
    pub image: Arc<RenderImage>,
}

/// How many kitty graphics images a session keeps before it drops its oldest; a program that keeps sending would else grow the cache without bound.
const IMAGE_LIMIT: usize = 256;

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
}

impl Graphics {
    /// Applies an action: stores an image, drops one named, or replies to a query. `foreground` is the pid yazi gives images it sends without an `i=`; `caret` is where the cursor stands, where `a=T` shows it.
    pub fn apply(
        &mut self,
        action: Option<Action>,
        foreground: i32,
        caret: (usize, usize),
    ) -> Option<Vec<u8>> {
        let action = action?;
        match action {
            Action::Transmit {
                id,
                format,
                size,
                more,
                continued,
                anchor,
                spanned,
                data,
            } => {
                if data.is_empty() && !more {
                    return None;
                }
                // Without `i=` the terminal assigns one: yazi writes its pid mod 0x1000000 into each cell's colour.
                let assigned = (foreground as u32) % 0x1000000;
                // Only a chunk with no action letter inherits the last header; `a=T` with no `i=` is a new image of its own.
                let (span, anchored) = (spanned, anchor);
                let header = match id {
                    Some(id) => Header {
                        id,
                        format,
                        size,
                        span,
                        anchor: anchored,
                    },
                    // A continuation inherits the last header whole: a bare `m=` block carries
                    // no action letter, and the anchor its first block named stays the one.
                    None if continued => self.last.unwrap_or(Header {
                        id: assigned,
                        format,
                        size,
                        span,
                        anchor: anchored,
                    }),
                    None => Header {
                        id: assigned,
                        format,
                        size,
                        span,
                        anchor: anchored,
                    },
                };
                self.last = Some(header);
                let (id, format, size, span, anchor) = (
                    header.id,
                    header.format,
                    header.size,
                    header.span,
                    header.anchor,
                );
                if let Some(size) = size {
                    self.sizes.insert(id, size);
                }
                let buffer = self.chunks.entry(id).or_default();
                buffer.extend_from_slice(&data);
                if more {
                    return None;
                }
                let pixels = self.chunks.remove(&id).unwrap_or_default();
                let size = self.sizes.remove(&id);
                match image(&pixels, format, size) {
                    Some(image) => {
                        // A virtual placement (`U=1`, yazi's `a=T,C=1,U=1` among it) waits for
                        // the grid's placeholders to say where it stands, so its cell stays (0, 0).
                        // A plain `a=T` shows it where the cursor stands.
                        // A virtual placement (`U=1`, yazi's `a=T,C=1,U=1` among it) waits for
                        // the grid's placeholders to say where it stands, so its cell stays (0, 0).
                        // A plain `a=T` shows it where the cursor stands.
                        // A virtual placement keeps a span of (0, 0) when it named no
                        // rows and columns: its cell stays (0, 0) either way, and the
                        // grid's placeholders say where it stands.
                        let (cell, span) = match (span, anchor) {
                            (Some(span), _) => ((0, 0), span),
                            (None, true) => (caret, (0, 0)),
                            (None, false) => ((0, 0), (0, 0)),
                        };
                        self.images.insert(
                            id,
                            Shown {
                                id,
                                cell,
                                span,
                                image: Arc::new(image),
                            },
                        );
                        self.push(id);
                        log::debug!(
                            "terminal: kitty graphics image {id} holds {}, shown at row {} col {}, span {}x{}",
                            pixels.len(),
                            cell.0,
                            cell.1,
                            span.0,
                            span.1
                        );
                    }
                    None => log::warn!(
                        "terminal: kitty graphics image {id} is no {format} pixels",
                        id = id
                    ),
                }
                None
            }
            Action::Place { id, .. } => {
                if let Some(id) = id
                    && !self.images.contains_key(&id)
                {
                    log::debug!("terminal: kitty graphics places image {id} it never got");
                }
                None
            }
            Action::Delete { id, all } => {
                log::debug!(
                    "terminal: it holds {} images before this drop",
                    self.count()
                );
                if all {
                    self.images.clear();
                    self.chunks.clear();
                    self.seen.clear();
                    log::debug!("terminal: kitty graphics cleared every image");
                } else if let Some(id) = id {
                    self.images.remove(&id);
                    self.chunks.remove(&id);
                    self.seen.retain(|seen| *seen != id);
                    log::debug!("terminal: kitty graphics dropped image {id}");
                }
                None
            }
            Action::Query { id } => {
                let id = id.unwrap_or(0);
                Some(format!("\x1b_Gi={id};OK\x1b\\").into_bytes())
            }
        }
    }

    /// Notes `id` as the newest image and drops the oldest past the limit.
    fn push(&mut self, id: u32) {
        self.seen.retain(|seen| *seen != id);
        self.seen.push_back(id);
        while self.images.len() > IMAGE_LIMIT {
            let Some(old) = self.seen.pop_front() else {
                break;
            };
            if old == id {
                self.seen.push_back(old);
                break;
            }
            self.images.remove(&old);
            self.chunks.remove(&old);
            log::debug!("terminal: kitty graphics dropped oldest image {old} at the limit");
        }
    }

    /// How many images it holds, for the log.
    pub fn count(&self) -> usize {
        self.images.len()
    }

    /// The images waiting to be drawn, each with the cell it stands in.
    pub fn shown(&self) -> impl Iterator<Item = &Shown> {
        self.images.values()
    }

    /// Drops every image, for a full reset or the view's close.
    pub fn reset(&mut self) {
        self.images.clear();
        self.chunks.clear();
        self.sizes.clear();
        self.seen.clear();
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
