//! The command a program sends, and the fields of its header.

use base64::engine::{Engine, general_purpose::STANDARD};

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
        /// `a=T` shows the image where the cursor stands; `a=t` only holds it.
        anchor: bool,
        /// `U=1` makes a virtual placement: `r=` rows and `c=` columns of placeholders name its cells.
        spanned: Option<(u16, u16)>,
        /// `p=`, the number the placed image is known by.
        number: Option<u32>,
        /// `r=` rows and `c=` columns, which place an image that has no placeholders.
        cells: Option<(u16, u16)>,
        data: Vec<u8>,
    },
    /// Place an image already sent at the cursor, in cells or at its own size.
    Place {
        id: Option<u32>,
        number: Option<u32>,
        cells: Option<(u16, u16)>,
    },
    /// Delete what its `d=` names.
    Delete { at: Where, data: bool },
    /// Ask whether the protocol is supported; answered with `OK`.
    Query { id: Option<u32> },
}

/// What a delete takes, as its `d=` letter says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Where {
    /// `a`: every image's placements.
    All,
    /// `i`: the placements of the image `i=`.
    Image(u32),
    /// `p`: the placement numbered `p=`, and `q` the one that number names of image `i=`.
    Placement { number: u32, image: Option<u32> },
    /// `c`: the placements that cover the cursor's cell.
    Cursor,
}

/// How much of an answer a program asked for, as kitty's `q` reads: the reply to a command that worked, errors alone, or none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Quiet {
    #[default]
    No,
    /// `q=1`: a command that worked is answered nothing.
    Ok,
    /// `q=2`, and every value past it: nothing is answered, a failure too.
    All,
}

impl Quiet {
    /// What `q=` asked for; none when the command named no `q`, so a continuation chunk keeps its transmission's.
    fn of(value: Option<u32>) -> Option<Self> {
        Some(match value? {
            0 => Quiet::No,
            1 => Quiet::Ok,
            _ => Quiet::All,
        })
    }
}

/// What a graphics sequence asked for, or what this terminal cannot take of it.
pub(crate) enum Command {
    Take {
        action: Action,
        /// The `q=` this command named; none when it named none.
        quiet: Option<Quiet>,
    },
    /// A sequence it does not do, or one whose data it cannot read; `why` names the code the spec gives, then the reason.
    Refuse {
        id: Option<u32>,
        quiet: Option<Quiet>,
        why: String,
    },
}

/// Reads an action out of a scanned APC body; none for an empty one.
pub(crate) fn read(body: &[u8]) -> Option<Command> {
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
    let (id, quiet) = (field("i="), Quiet::of(field("q=")));
    let take = |action: Action| Some(Command::Take { action, quiet });
    let refuse = |id: Option<u32>, why: &str| {
        Some(Command::Refuse {
            id,
            quiet,
            why: why.to_owned(),
        })
    };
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
            let Some(bytes) = decode(data) else {
                return refuse(id, "EINVAL: the data is no base64");
            };
            // Uppercase `T` shows the image where the cursor stands; lowercase `t` only holds it.
            let anchor = matches!(action, None | Some("T"));
            let cells = cell_span(&field);
            let spanned = (field("U=") == Some(1)).then(|| cells.unwrap_or((0, 0)));
            take(Action::Transmit {
                id,
                format,
                size,
                more,
                continued: action.is_none(),
                anchor,
                spanned,
                number: field("p="),
                cells,
                data: bytes,
            })
        }
        Some("p") => match id {
            Some(id) => take(Action::Place {
                id: Some(id),
                number: field("p="),
                cells: cell_span(&field),
            }),
            None => refuse(None, "EINVAL: image ID required"),
        },
        Some("d") => {
            // `d=` says what goes: `a` all placements, `A` every image, `i` one image's, `I` that image too.
            let letter = meta
                .split(',')
                .find_map(|field| field.strip_prefix("d="))
                .and_then(|value| value.chars().next());
            let named = |data: bool| match id {
                Some(id) => take(Action::Delete {
                    at: Where::Image(id),
                    data,
                }),
                None => refuse(None, "EINVAL: image ID required"),
            };
            let numbered = |letter: char| match field("p=") {
                // `q` names the placement of one image; `p` the placement alone.
                Some(number) => match (matches!(letter, 'q' | 'Q'), id) {
                    (true, None) => refuse(None, "EINVAL: image ID required"),
                    (true, image) => take(Action::Delete {
                        at: Where::Placement { number, image },
                        data: letter.is_ascii_uppercase(),
                    }),
                    (false, _) => take(Action::Delete {
                        at: Where::Placement {
                            number,
                            image: None,
                        },
                        data: letter.is_ascii_uppercase(),
                    }),
                },
                None => refuse(id, "EINVAL: placement ID required"),
            };
            match letter {
                Some('a') => take(Action::Delete {
                    at: Where::All,
                    data: false,
                }),
                Some('A') => take(Action::Delete {
                    at: Where::All,
                    data: true,
                }),
                Some('i') => named(false),
                Some('I') => named(true),
                Some('c') => take(Action::Delete {
                    at: Where::Cursor,
                    data: false,
                }),
                Some('C') => take(Action::Delete {
                    at: Where::Cursor,
                    data: true,
                }),
                Some('p' | 'q' | 'P' | 'Q') => numbered(letter.expect("a letter")),
                Some(other) => refuse(id, &format!("ENOTSUP: no delete {other}")),
                None => refuse(id, "EINVAL: no d= says what to delete"),
            }
        }
        Some("q") => match id {
            Some(id) => take(Action::Query { id: Some(id) }),
            None => refuse(None, "EINVAL: image ID required"),
        },
        Some(action) => refuse(id, &format!("ENOTSUP: no action {action}")),
    }
}

/// `r=` rows and `c=` columns, which place an image that has no placeholders; none when either is missing.
fn cell_span(field: &impl Fn(&str) -> Option<u32>) -> Option<(u16, u16)> {
    match (field("r="), field("c=")) {
        (Some(rows), Some(columns)) if rows > 0 && columns > 0 => Some((
            rows.min(u32::from(u16::MAX)) as u16,
            columns.min(u32::from(u16::MAX)) as u16,
        )),
        _ => None,
    }
}

/// Decodes a chunk's base64, or none where it fails.
fn decode(data: &str) -> Option<Vec<u8>> {
    STANDARD.decode(data.trim_end()).ok()
}

/// The answer a command earns: nothing when it named no id, when `q` leaves it out, or when it says `OK` and `q=1` keeps that to itself.
pub(super) fn answer(id: Option<u32>, quiet: Quiet, said: &str) -> Option<Vec<u8>> {
    let id = id?;
    if quiet == Quiet::All || (quiet == Quiet::Ok && said == "OK") {
        return None;
    }
    log::debug!("terminal: kitty graphics answers image {id}: {said}");
    Some(format!("\x1b_Gi={id};{said}\x1b\\").into_bytes())
}

/// A transmission's header, kept so continuation chunks may inherit it.
#[derive(Clone, Copy)]
pub(super) struct Header {
    pub(super) id: u32,
    /// The id the program wrote; none when the terminal named the image, since its id is the foreground's pid.
    pub(super) named: Option<u32>,
    pub(super) format: u8,
    pub(super) size: Option<(u32, u32)>,
    /// `U=1`'s rows and columns, when the transmission is a virtual placement.
    pub(super) span: Option<(u16, u16)>,
    /// `a=T` or `a=t`, which anchors the image where the cursor stands.
    pub(super) anchor: bool,
    /// What the transmission asked for quiet; a continuation chunk names none and keeps this one, as kitty reads it.
    pub(super) quiet: Quiet,
}
