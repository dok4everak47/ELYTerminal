//! The box's continuous rounded corners, as SwiftUI draws GhosttyEXTREME's avatar, and clipping to them.

use std::sync::OnceLock;

use gpui::{Bounds, Hsla, PathBuilder, Pixels, Point, Window, point, px, size};

use super::BOX;
use super::art;

/// The box's corner radius, as the source rounds its avatar.
const RADIUS: f32 = 6.;

/// SwiftUI's continuous corner per radius: its curve starts this far in from each corner.
const REACH: f32 = 1.528665;

/// The corner's three cubics in radii, each the two controls and end from the one before, inward then down.
const CURVE: [[f32; 6]; 3] = [
    [1.08849, 0., 0.868407, 0., 0.631494, 0.0749114],
    [0.372824, 0.16906, 0.16906, 0.372824, 0.0749114, 0.631494],
    [0., 0.868407, 0., 1.08849, 0., 1.528665],
];

/// The points each cubic is sampled at for the clip polygon.
const CUBIC_STEPS: usize = 24;

/// One cubic of a corner's curve: its end and two controls, from the corner's start.
struct Seg {
    to: (f32, f32),
    c1: (f32, f32),
    c2: (f32, f32),
}

/// The corner's three cubics from its start on the top edge to its end on the right edge, from that start.
fn segments(radius: f32) -> [Seg; 3] {
    let p = REACH * radius;
    CURVE.map(|[a, b, c, d, e, f]| Seg {
        to: (p - e * radius, f * radius),
        c1: (p - a * radius, b * radius),
        c2: (p - c * radius, d * radius),
    })
}

/// The box's outline about its middle, sampled into a convex polygon, once.
fn outline() -> &'static [(f32, f32)] {
    static OUTLINE: OnceLock<Vec<(f32, f32)>> = OnceLock::new();
    OUTLINE.get_or_init(|| sampled(BOX / 2., RADIUS))
}

/// The hairline's outline, a point inside the box, once.
fn hairline_outline() -> &'static [(f32, f32)] {
    static OUTLINE: OnceLock<Vec<(f32, f32)>> = OnceLock::new();
    OUTLINE.get_or_init(|| sampled(BOX / 2. - 0.5, RADIUS - 0.5))
}

/// `half`'s square with `radius`'s continuous corners, sampled into a convex polygon.
fn sampled(half: f32, radius: f32) -> Vec<(f32, f32)> {
    let start = (half - REACH * radius, -half);
    let turn = |turns: usize, (x, y): (f32, f32)| match turns {
        0 => (x, y),
        1 => (-y, x),
        2 => (-x, -y),
        _ => (y, -x),
    };
    let mut points = Vec::with_capacity(4 * 3 * CUBIC_STEPS + 1);
    points.push(start);
    for turns in 0..4 {
        let mut from = (0., 0.);
        for seg in segments(radius) {
            let at = |(x, y): (f32, f32)| turn(turns, (start.0 + x, start.1 + y));
            let (a, b, c, d) = (at(from), at(seg.c1), at(seg.c2), at(seg.to));
            for step in 1..=CUBIC_STEPS {
                points.push(cubic(a, b, c, d, step as f32 / CUBIC_STEPS as f32));
            }
            from = seg.to;
        }
    }
    points
}

/// The point `t` along the cubic from `a` to `d` through `b` and `c`.
fn cubic(a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32), t: f32) -> (f32, f32) {
    (mix(a.0, b.0, c.0, d.0, t), mix(a.1, b.1, c.1, d.1, t))
}

/// The point `t` along one dimension's cubic.
fn mix(a: f32, b: f32, c: f32, d: f32, t: f32) -> f32 {
    let u = 1. - t;
    u * u * u * a + 3. * u * u * t * b + 3. * u * t * t * c + t * t * t * d
}

/// How far from the middle the box reaches at `x`.
fn drop(x: f32) -> f32 {
    let half = BOX / 2.;
    let start = half - REACH * RADIUS;
    if x.abs() <= start {
        half
    } else {
        half - profile((x.abs() - start).min(REACH * RADIUS))
    }
}

/// How far down the corner's curve has come `u` in from its start.
fn profile(u: f32) -> f32 {
    let p = REACH * RADIUS;
    if u <= 0. {
        return 0.;
    }
    if u >= p {
        return p;
    }
    let (mut x0, mut y0) = (0., 0.);
    for seg in segments(RADIUS) {
        let (x1, y1) = seg.to;
        if u <= x1 {
            let t = solve(u, x0, seg.c1.0, seg.c2.0, x1);
            return mix(y0, seg.c1.1, seg.c2.1, y1, t);
        }
        (x0, y0) = (x1, y1);
    }
    p
}

/// The `t` where one dimension's cubic reaches `target`.
fn solve(target: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    let (mut low, mut high) = (0., 1.);
    for _ in 0..32 {
        let mid = (low + high) / 2.;
        if mix(a, b, c, d, mid) < target {
            low = mid;
        } else {
            high = mid;
        }
    }
    (low + high) / 2.
}

/// Whether `(x, y)` lies in the box's outline.
fn inside(x: f32, y: f32) -> bool {
    x.abs() <= BOX / 2. && y.abs() <= drop(x) + 1e-4
}

/// What of a mark's rect the box shows: all of it, its part inside the corners, or nothing.
enum Piece {
    Whole((f32, f32, f32, f32)),
    Cut(Vec<(f32, f32)>),
    None,
}

/// The part of the rect `at` with `(w, h)`, about the box's middle, that the box shows.
fn piece(at: (f32, f32), (w, h): (f32, f32)) -> Piece {
    let half = BOX / 2.;
    let (x0, y0) = (at.0.max(-half), at.1.max(-half));
    let (x1, y1) = ((at.0 + w).min(half), (at.1 + h).min(half));
    if x1 <= x0 || y1 <= y0 {
        return Piece::None;
    }
    let corners = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)];
    if corners.into_iter().all(|(x, y)| inside(x, y)) {
        return Piece::Whole((x0, y0, x1, y1));
    }
    let points = cut(outline(), (x0, y0, x1, y1));
    if points.len() < 3 {
        Piece::None
    } else {
        Piece::Cut(points)
    }
}

/// `polygon` clipped to the rect `[x0, x1] × [y0, y1]`.
fn cut(polygon: &[(f32, f32)], (x0, y0, x1, y1): (f32, f32, f32, f32)) -> Vec<(f32, f32)> {
    let sides = [(true, x0), (true, x1), (false, y0), (false, y1)];
    let mut points = polygon.to_vec();
    for (i, &(on_x, bound)) in sides.iter().enumerate() {
        if points.is_empty() {
            break;
        }
        let inside = |point: (f32, f32)| {
            let value = if on_x { point.0 } else { point.1 };
            if i % 2 == 0 {
                value >= bound
            } else {
                value <= bound
            }
        };
        let mut kept = Vec::with_capacity(points.len() + 4);
        for (j, &point) in points.iter().enumerate() {
            let before = points[(j + points.len() - 1) % points.len()];
            if inside(point) != inside(before) {
                kept.push(cross(before, point, on_x, bound));
            }
            if inside(point) {
                kept.push(point);
            }
        }
        points = kept;
    }
    points
}

/// Where the segment from `a` to `b` crosses the side at `bound` along `on_x`.
fn cross(a: (f32, f32), b: (f32, f32), on_x: bool, bound: f32) -> (f32, f32) {
    let (from, to) = if on_x { (a.0, b.0) } else { (a.1, b.1) };
    let t = (bound - from) / (to - from);
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

/// Paints the box's ground in the source's ink, on the source's continuous outline.
pub(super) fn ground(center: (f32, f32), window: &mut Window) {
    fill(outline(), art::ink().opacity(0.6), center, window);
}

/// Paints the source's one-point hairline just inside that outline.
pub(super) fn hairline(center: (f32, f32), window: &mut Window) {
    stroke(hairline_outline(), center, window);
}

/// Paints a box `half` from its middle in the source's ink, its corners scaled with it.
pub(super) fn ground_of(center: (f32, f32), half: f32, window: &mut Window) {
    fill(
        &sampled(half, half / 2.),
        art::ink().opacity(0.6),
        center,
        window,
    );
}

/// Paints the hairline just inside a box `half` from its middle.
pub(super) fn hairline_of(center: (f32, f32), half: f32, window: &mut Window) {
    stroke(&sampled(half - 0.5, half / 2. - 0.5), center, window);
}

/// Paints the closed polygon `points` about `center` as one point's line.
fn stroke(points: &[(f32, f32)], center: (f32, f32), window: &mut Window) {
    let mut builder = PathBuilder::stroke(px(1.));
    builder.move_to(at(points[0], center));
    for &point in &points[1..] {
        builder.line_to(at(point, center));
    }
    builder.close();
    match builder.build() {
        Ok(path) => window.paint_path(path, art::line()),
        Err(error) => log::error!("sessions: a critter's hairline failed to draw: {error}"),
    }
}

/// Paints one rect about the box's middle, clipped to its continuous corners.
pub(super) fn paint(
    at: (f32, f32),
    (w, h): (f32, f32),
    color: Hsla,
    center: (f32, f32),
    window: &mut Window,
) {
    match piece(at, (w, h)) {
        Piece::None => {}
        Piece::Whole(rect) => paint_rect(rect, color, center, window),
        Piece::Cut(points) => fill(&points, color, center, window),
    }
}

/// Whether a rect's edges land on whole device pixels, where a quad and a path paint alike.
fn on_device((x0, y0, x1, y1): (f32, f32, f32, f32), center: (f32, f32), scale: f32) -> bool {
    let lands = |v: f32| {
        let device = v * scale;
        (device - device.round()).abs() < 1e-3
    };
    lands(center.0 + x0) && lands(center.0 + x1) && lands(center.1 + y0) && lands(center.1 + y1)
}

/// Paints a rect: a quad on whole device pixels, as gpui snaps one, else a path, which antialiases it.
fn paint_rect(
    (x0, y0, x1, y1): (f32, f32, f32, f32),
    color: Hsla,
    center: (f32, f32),
    window: &mut Window,
) {
    if on_device((x0, y0, x1, y1), center, window.scale_factor()) {
        let corner = point(px(center.0 + x0), px(center.1 + y0));
        let bounds = Bounds::new(corner, size(px(x1 - x0), px(y1 - y0)));
        window.paint_quad(gpui::fill(bounds, color));
    } else {
        let rect = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
        fill(&rect, color, center, window);
    }
}

/// Paints the polygon `points`, about the box's middle, in `color`.
fn fill(points: &[(f32, f32)], color: Hsla, center: (f32, f32), window: &mut Window) {
    if points.len() < 3 {
        return;
    }
    let mut builder = PathBuilder::fill();
    builder.move_to(at(points[0], center));
    for &point in &points[1..] {
        builder.line_to(at(point, center));
    }
    builder.close();
    match builder.build() {
        Ok(path) => window.paint_path(path, color),
        Err(error) => log::error!("sessions: a critter's outline failed to draw: {error}"),
    }
}

/// A point about the box's middle, as the window takes it.
fn at((x, y): (f32, f32), center: (f32, f32)) -> Point<Pixels> {
    point(px(center.0 + x), px(center.1 + y))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The area a polygon of points about the middle encloses.
    fn area(points: &[(f32, f32)]) -> f32 {
        let mut sum = 0.;
        for i in 0..points.len() {
            let (x0, y0) = points[i];
            let (x1, y1) = points[(i + 1) % points.len()];
            sum += x0 * y1 - x1 * y0;
        }
        (sum / 2.).abs()
    }

    /// Whether a point lies in the box, as the outline itself draws it.
    fn within(x: f32, y: f32) -> bool {
        x.abs() <= BOX / 2. + 1e-3 && y.abs() <= drop(x) + 0.02
    }

    #[test]
    fn the_corner_is_swiftui_s_continuous_one() {
        let half = BOX / 2.;
        // SwiftUI's RoundedRectangle(cornerRadius: 6, style: .continuous) on this 24-point box.
        assert!(
            (drop(half) - 2.8280103).abs() < 1e-4,
            "the curve ends on the side"
        );
        assert!(
            (drop(2.8280103) - half).abs() < 1e-4,
            "the curve starts on the top"
        );
        assert!(drop(3.3280103) < half, "the curve has begun");
        assert!(
            drop(half - RADIUS) < half,
            "a circle would keep the top there"
        );
    }

    #[test]
    fn the_outline_follows_swiftui_s_cubics() {
        let has = |(x, y): (f32, f32)| {
            outline()
                .iter()
                .any(|&p| (p.0 - x).abs() < 1e-4 && (p.1 - y).abs() < 1e-4)
        };
        assert!(has((8.211036, -11.550532)), "the first cubic ends here");
        assert!(has((11.550532, -8.211036)), "the second cubic ends here");
        assert!(has((12., -2.8280103)), "the third cubic ends here");
        assert!(has((5.976863, -11.943817)), "the first cubic's middle");
        assert!(has((10.250957, -10.250957)), "the second cubic's middle");
        assert!(has((11.943817, -5.976863)), "the third cubic's middle");
        assert!(
            hairline_outline()
                .iter()
                .any(|&p| (p.0 - 3.092343).abs() < 1e-4 && (p.1 + 11.5).abs() < 1e-4),
            "the border starts where SwiftUI's inset shape does"
        );
    }

    #[test]
    fn the_outline_follows_the_corner_s_curve() {
        for &(x, y) in outline() {
            let off_x = (y.abs() - drop(x)).abs();
            let off_y = (x.abs() - drop(y)).abs();
            assert!(off_x.min(off_y) < 1e-3, "({x}, {y}) is off the outline");
        }
    }

    #[test]
    fn the_box_clips_marks_to_its_continuous_corners() {
        match piece((10., -12.), (2.5, 2.5)) {
            Piece::Cut(points) => {
                let area = area(&points);
                assert!(area > 0., "a sliver stays");
                assert!(area < 2.5 * 2.5, "the corner cuts the dot");
                for &(x, y) in &points {
                    assert!(within(x, y), "({x}, {y}) is outside the box");
                }
            }
            _ => panic!("the corner cuts the dot"),
        }
        assert!(matches!(piece((-2., 1.), (2.5, 2.5)), Piece::Whole(_)));
        assert!(matches!(piece((13., -2.), (2.5, 2.5)), Piece::None));
        assert!(matches!(piece((11., -10.), (2., 2.)), Piece::Cut(_)));
    }

    #[test]
    fn a_cell_between_device_pixels_is_a_path_and_one_on_them_a_quad() {
        let center = (100., 100.);
        assert!(
            on_device((0., 0., 2., 2.), center, 2.),
            "Claude's 2 points at 2x"
        );
        assert!(
            !on_device((0., 0., 1.6, 1.6), center, 2.),
            "Hermes' 1.6 points at 2x land between"
        );
        assert!(
            !on_device((0.5, 0., 2.5, 2.), center, 1.),
            "a 2.5-point dot at 1x lands between"
        );
    }
}
