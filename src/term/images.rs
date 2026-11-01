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
    let scale = window.scale_factor();
    let device = (
        f32::from(cell.width) * scale,
        f32::from(cell.height) * scale,
    );
    for (placement, shown) in graphics.placed() {
        let Some(row) = rows.iter().position(|row| row.line == placement.line) else {
            log::trace!(
                "images: the placement of image {} stands off the screen, on line {}",
                placement.image,
                placement.line
            );
            continue;
        };
        let cells = placement
            .cells
            .unwrap_or_else(|| span(placement.pixels, device));
        let target = Bounds {
            origin: origin
                + point(
                    cell.width * placement.column as f32,
                    cell.height * row as f32,
                ),
            size: size(
                cell.width * f32::from(cells.1),
                cell.height * f32::from(cells.0),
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
            placement.line + i32::from(cells.0),
            placement.column,
            placement.column + cells.1 as usize
        );
    }
}

/// The cells an image takes of its own size: its pixels over the cell's, each rounded up, and never none.
pub(crate) fn span(pixels: (u32, u32), cell: (f32, f32)) -> (u16, u16) {
    let cells = |pixels: u32, cell: f32| {
        if cell <= 0.0 {
            return 1;
        }
        let cells = (pixels as f32 / cell).ceil().max(1.0);
        (cells.min(f32::from(u16::MAX))) as u16
    };
    (cells(pixels.1, cell.1), cells(pixels.0, cell.0))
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

#[cfg(test)]
mod tests {
    use super::span;

    #[test]
    fn an_image_takes_as_many_cells_as_its_pixels_need() {
        assert_eq!(
            span((64, 64), (22.0, 58.0)),
            (2, 3),
            "two rows, three columns"
        );
        assert_eq!(
            span((44, 116), (22.0, 58.0)),
            (2, 2),
            "an exact fit takes no more"
        );
        assert_eq!(
            span((45, 117), (22.0, 58.0)),
            (3, 3),
            "a pixel past the fit takes another cell"
        );
        assert_eq!(span((1, 1), (22.0, 58.0)), (1, 1), "never no cell at all");
        assert_eq!(
            span((10, 10), (0.0, 0.0)),
            (1, 1),
            "a cell of no size divides nothing"
        );
    }
}
