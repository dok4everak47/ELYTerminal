//! The marks GhosttyEXTREME draws around its critter, in its 34-point canvas and clipped to the box.

use gpui::{Bounds, Hsla, Window, point, px, size};

use super::art;
use super::{BOX, Mood};

/// The box's corner radius, as the source rounds its avatar.
pub(super) const RADIUS: f32 = 6.;

/// One decoration: its rect about the canvas's middle, and whether the source rounds its origin.
pub(super) struct Mark {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) w: f32,
    pub(super) h: f32,
    pub(super) color: Hsla,
    pub(super) dot: bool,
}

impl Mark {
    fn dot(x: f32, y: f32, color: Hsla, side: f32) -> Self {
        Self {
            x,
            y,
            w: side,
            h: side,
            color,
            dot: true,
        }
    }

    fn bar(x: f32, y: f32, w: f32, h: f32, color: Hsla) -> Self {
        Self {
            x,
            y,
            w,
            h,
            color,
            dot: false,
        }
    }
}

/// The mood's marks around the critter, in GhosttyEXTREME's 34-point canvas.
pub(super) fn marks(mood: Mood, frame: u64) -> Vec<Mark> {
    let mut marks = Vec::new();
    match mood {
        Mood::Thinking => {
            for i in 0..3u64 {
                let on = (frame / 3) % 4 > i;
                let color = art::text().opacity(if on { 0.95 } else { 0.2 });
                marks.push(Mark::dot(
                    7. + i as f32 * 3.,
                    -9. - i as f32 * 3.,
                    color,
                    2.5,
                ));
            }
        }
        Mood::Reading => {
            let y = -7. + (frame % 8) as f32 * 2.;
            marks.push(Mark::bar(-12., y, 24., 1.5, art::core().opacity(0.9)));
        }
        Mood::Editing => {
            for i in 0..4u64 {
                if (frame + i * 3) % 5 < 2 {
                    marks.push(Mark::dot(-8. + i as f32 * 5., 10., art::gold(), 2.5));
                }
            }
        }
        Mood::Running => {
            let color = art::core().opacity(if frame % 6 < 3 { 1. } else { 0.3 });
            for (x, y) in [(12., -3.), (13.5, -1.5), (12., 0.), (15., 1.)] {
                marks.push(Mark::dot(x, y, color, 2.));
            }
        }
        Mood::Waiting => {
            if frame % 4 < 2 {
                marks.push(Mark::bar(-1.5, -17., 3., 6., art::warn()));
                marks.push(Mark::bar(-1.5, -10., 3., 2.5, art::warn()));
            }
        }
        Mood::Celebrating => {
            let spots = [
                (-12., -9.),
                (11., -10.),
                (-13., 5.),
                (12., 6.),
                (0., -14.),
                (-6., 11.),
                (7., 12.),
            ];
            for (i, (x, y)) in spots.iter().enumerate() {
                let i = i as u64;
                if (frame + i * 2) % 7 < 3 {
                    marks.push(Mark::dot(*x, *y, art::gold(), 2.5));
                    if (frame + i).is_multiple_of(3) {
                        let faint = art::gold().opacity(0.6);
                        marks.push(Mark::dot(x - 2., y + 0.5, faint, 2.));
                        marks.push(Mark::dot(x + 2.5, y + 0.5, faint, 2.));
                    }
                }
            }
        }
        Mood::Failed => {
            let color = art::danger().opacity(if frame % 8 < 4 { 1. } else { 0.4 });
            for d in -2..=2 {
                let d = d as f32;
                marks.push(Mark::dot(11. + d, -11. + d, color, 2.));
                marks.push(Mark::dot(11. + d, -11. - d, color, 2.));
            }
        }
        Mood::Idle => {}
    }
    marks
}

/// Paints `marks` about `center`, as the source clips them to the box's rounded corners.
pub(super) fn draw(marks: &[Mark], center: (f32, f32), window: &mut Window) {
    for mark in marks {
        let (x, y) = origin(mark, center);
        paint(
            (x - center.0, y - center.1),
            (mark.w, mark.h),
            mark.color,
            center,
            window,
        );
    }
}

/// Where a mark starts: the source rounds a dot's origin and leaves a bar's as it is.
fn origin(mark: &Mark, center: (f32, f32)) -> (f32, f32) {
    if mark.dot {
        ((center.0 + mark.x).round(), (center.1 + mark.y).round())
    } else {
        (center.0 + mark.x, center.1 + mark.y)
    }
}

/// Paints one rect about `center`, clipped to the box's rounded corners.
pub(super) fn paint(
    at: (f32, f32),
    (w, h): (f32, f32),
    color: Hsla,
    center: (f32, f32),
    window: &mut Window,
) {
    for (x, y, w, h) in inside(at, (w, h)) {
        let at = point(px(center.0 + x), px(center.1 + y));
        window.paint_quad(gpui::fill(Bounds::new(at, size(px(w), px(h))), color));
    }
}

/// The parts of a rect inside the rounded corners: strips across x, the arc taken at each strip's outer edge.
fn inside(at: (f32, f32), (w, h): (f32, f32)) -> Vec<(f32, f32, f32, f32)> {
    let half = BOX / 2.;
    let inner = half - RADIUS;
    let (x0, y0) = (at.0.max(-half), at.1.max(-half));
    let (x1, y1) = ((at.0 + w).min(half), (at.1 + h).min(half));
    if x1 <= x0 || y1 <= y0 {
        return Vec::new();
    }
    if x0 >= -inner && x1 <= inner || y0 >= -inner && y1 <= inner {
        return vec![(x0, y0, x1 - x0, y1 - y0)];
    }
    const STRIP: f32 = 0.5;
    let mut pieces = Vec::new();
    let mut x = x0;
    while x < x1 {
        let next = (x + STRIP).min(x1);
        let edge = x.abs().max(next.abs());
        let drop = if edge <= inner {
            half
        } else {
            inner
                + (RADIUS * RADIUS - (edge - inner) * (edge - inner))
                    .max(0.)
                    .sqrt()
        };
        let top = y0.max(-drop);
        let bottom = y1.min(drop);
        if bottom > top {
            pieces.push((x, top, next - x, bottom - top));
        }
        x = next;
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether a point lies inside the box's rounded outline.
    fn within(x: f32, y: f32) -> bool {
        let half = BOX / 2.;
        let inner = half - RADIUS;
        let off = |v: f32| (v.abs() - inner).max(0.);
        x.abs() <= half && y.abs() <= half && off(x).hypot(off(y)) <= RADIUS + 1e-3
    }

    #[test]
    fn every_mood_stays_inside_the_source_canvas() {
        const HALF: f32 = 17.;
        for mood in [
            Mood::Idle,
            Mood::Thinking,
            Mood::Reading,
            Mood::Editing,
            Mood::Running,
            Mood::Waiting,
            Mood::Celebrating,
            Mood::Failed,
        ] {
            for frame in 0..mood.loop_len() {
                for mark in marks(mood, frame) {
                    assert!(
                        mark.x >= -HALF && mark.x + mark.w <= HALF,
                        "{mood:?} frame {frame}: x {} leaves the canvas",
                        mark.x
                    );
                    assert!(
                        mark.y >= -HALF && mark.y + mark.h <= HALF,
                        "{mood:?} frame {frame}: y {} leaves the canvas",
                        mark.y
                    );
                }
            }
        }
    }

    #[test]
    fn the_box_clips_marks_to_its_rounded_corners() {
        let dot = Mark::dot(10., -12., art::gold(), 2.5);
        let pieces = inside((dot.x, dot.y), (dot.w, dot.h));
        let area: f32 = pieces.iter().map(|(_, _, w, h)| w * h).sum();
        assert!(!pieces.is_empty(), "a sliver stays");
        assert!(area < 2.5 * 2.5, "the corner cuts the dot");
        for (x, y, w, h) in pieces {
            for (px, py) in [(x, y), (x + w, y), (x, y + h), (x + w, y + h)] {
                assert!(within(px, py), "({px}, {py}) is outside the rounded box");
            }
        }
        assert_eq!(
            inside((-2., 1.), (2.5, 2.5)),
            vec![(-2., 1., 2.5, 2.5)],
            "a dot inside stays whole"
        );
        assert!(
            inside((13., -2.), (2.5, 2.5)).is_empty(),
            "a mark past the box paints nothing"
        );
    }

    #[test]
    fn a_dot_rounds_its_origin_and_a_bar_keeps_it() {
        let center = (12.5, 12.5);
        assert_eq!(
            origin(&Mark::dot(7., -3., art::warn(), 2.5), center),
            (20., 10.)
        );
        assert_eq!(
            origin(&Mark::bar(-1.5, -17., 3., 6., art::warn()), center),
            (11., -4.5),
            "the waiting mark keeps its half point"
        );
    }
}
