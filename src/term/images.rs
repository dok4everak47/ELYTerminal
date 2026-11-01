//! The inline images a program sent through the kitty graphics protocol: one the terminal placed
//! stands over the cells its placement names, on the grid line it was put on, and a virtual one
//! stands where the grid's placeholders name.

use std::collections::HashMap;

use gpui::{Bounds, Corners, Pixels, Point, Size, Window, point, px, size};

use super::frame::Row;
use super::graphics::{Graphics, Shown};

/// Paints the images the terminal placed itself, each stretched over the cells it was put in and clipped to the grid.
pub fn paint(
    bounds: Bounds<Pixels>,
    cell: Size<Pixels>,
    rows: &[Row],
    graphics: &Graphics,
    window: &mut Window,
) {
    let origin = bounds.origin;
    for (placement, shown) in graphics.placed() {
        let Some(row) = rows.iter().position(|row| row.line == placement.line) else {
            log::trace!(
                "images: the placement of image {} stands off the screen, on line {}",
                placement.image,
                placement.line
            );
            continue;
        };
        let target = Bounds {
            origin: origin
                + point(
                    cell.width * placement.column as f32,
                    cell.height * row as f32,
                ),
            size: size(
                cell.width * f32::from(placement.cells.1),
                cell.height * f32::from(placement.cells.0),
            ),
        };
        // What the grid does not show is cut off, as kitty clips an image to its cells.
        let visible = target.intersect(&bounds);
        if visible.size.width <= px(0.) || visible.size.height <= px(0.) {
            continue;
        }
        if let Err(error) = window.paint_image(
            visible,
            target,
            Corners::all(px(0.)),
            shown.image.clone(),
            0,
            false,
        ) {
            log::error!(
                "terminal: the placement of image {} failed to paint: {error}",
                placement.image
            );
        }
        log::trace!(
            "images: image {} placed on screen row {row} from line {}, over rows {}..{} and columns {}..{}",
            placement.image,
            placement.line,
            placement.line,
            placement.line + i32::from(placement.cells.0),
            placement.column,
            placement.column + placement.cells.1 as usize
        );
    }
}

/// Paints each image at the placeholder cells it names, scaled with aspect ratio preserved.
pub fn paint_placeholders(
    origin: Point<Pixels>,
    cell: Size<Pixels>,
    rows: &[Row],
    graphics: &Graphics,
    window: &mut Window,
) {
    // Gather placeholder positions per image id
    let mut ids_to_cells: HashMap<u32, Vec<(usize, usize)>> = HashMap::new();
    for (row_idx, row) in rows.iter().enumerate() {
        for (col, _place, id) in &row.placeholders {
            ids_to_cells.entry(*id).or_default().push((row_idx, *col));
        }
    }

    for shown in graphics.shown() {
        if let Some(cells) = ids_to_cells.get(&shown.id) {
            draw_image(shown, cells, origin, cell, window);
        } else {
            log::trace!("images: image {} has no placeholders on screen", shown.id);
        }
    }
}

fn draw_image(
    shown: &Shown,
    cells: &[(usize, usize)],
    origin: Point<Pixels>,
    cell: Size<Pixels>,
    window: &mut Window,
) {
    let min_row = cells.iter().map(|(r, _)| r).min().copied().unwrap();
    let max_row = cells.iter().map(|(r, _)| r).max().copied().unwrap();
    let min_col = cells.iter().map(|(_, c)| c).min().copied().unwrap();
    let max_col = cells.iter().map(|(_, c)| c).max().copied().unwrap();
    let cols = max_col - min_col + 1;
    let rows_count = max_row - min_row + 1;

    // Target rectangle in device pixels from first to last placeholder cell
    let target = Bounds {
        origin: origin + point(cell.width * min_col as f32, cell.height * min_row as f32),
        size: size(cell.width * cols as f32, cell.height * rows_count as f32),
    };

    // Scale image to fit target, centered, preserving aspect ratio
    let img_wh = shown.image.size(0).width.0 as f32 / window.scale_factor();
    let img_hh = shown.image.size(0).height.0 as f32 / window.scale_factor();
    let scale = (target.size.width / img_wh).min(target.size.height / img_hh);
    let draw_size = size(img_wh * scale, img_hh * scale);
    let center = Bounds {
        origin: target.origin
            + point(
                (target.size.width - draw_size.width) * 0.5,
                (target.size.height - draw_size.height) * 0.5,
            ),
        size: draw_size,
    };

    if let Err(error) = window.paint_image(
        target,
        center,
        Corners::all(px(0.)),
        shown.image.clone(),
        0,
        false,
    ) {
        log::error!("terminal: an inline image failed to paint: {error}");
    }
}
