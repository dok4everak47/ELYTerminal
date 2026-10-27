//! The inline images a program sent through the kitty graphics protocol: one shown stands in the
//! cell the cursor held when its last byte arrived, and a virtual placement stands where the
//! grid's placeholders name.

use std::collections::HashMap;

use gpui::{Bounds, Corners, Pixels, Point, Size, Window, point, px, size};

use super::frame::Row;
use super::graphics::Graphics;

/// Paints each image at the placeholder cells it names, scaled with aspect ratio preserved.
pub fn paint(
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
            log::debug!("images: image {} has no placeholders on screen", shown.id);
        }
    }
}

fn draw_image(
    shown: &super::graphics::Shown,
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
