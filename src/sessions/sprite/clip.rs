//! The box's continuous rounded corners, as GhosttyEXTREME rounds its avatar, and clipping to them.

use std::sync::OnceLock;

use gpui::{Bounds, Hsla, PathBuilder, Pixels, Point, Window, point, px, size};

use super::BOX;
use super::art;

/// The box's corner radius, as the source rounds its avatar.
const RADIUS: f32 = 6.;

/// The smoothing of the source's continuous corner: Figma's value that nails Apple's shape.
const SMOOTHING: f32 = 0.6;

/// The points each of a corner's cubics is sampled at, and its arc.
const CUBIC_STEPS: usize = 24;
const ARC_STEPS: usize = 16;

/// One cubic of a corner's curve: its end and two controls, from the corner's start.
struct Seg {
    to: (f32, f32),
    c1: (f32, f32),
    c2: (f32, f32),
}

/// A continuous corner's curve, as Figma derives it from Apple's shape.
struct Corner {
    radius: f32,
    p: f32,
    a: f32,
    b: f32,
    c: f32,
    d: f32,
    arc: f32,
    first: f32,
    last: f32,
    k: f32,
}

impl Corner {
    fn new(radius: f32) -> Self {
        let p = (1. + SMOOTHING) * radius;
        let measure = 90. * (1. - SMOOTHING);
        let arc = (measure / 2.).to_radians().sin() * radius * std::f32::consts::SQRT_2;
        let p3 = radius * (((90. - measure) / 2.) / 2.).to_radians().tan();
        let beta = (45. * SMOOTHING).to_radians();
        let c = p3 * beta.cos();
        let d = c * beta.tan();
        let b = (p - arc - c - d) / 3.;
        let first = ((90. - measure) / 2.).to_radians();
        Self {
            radius,
            p,
            a: 2. * b,
            b,
            c,
            d,
            arc,
            first,
            last: first + measure.to_radians(),
            k: 4. / 3. * (measure.to_radians() / 4.).tan(),
        }
    }

    /// The corner's three cubics from its start on the top edge to its end on the right edge, from that start.
    fn segments(&self) -> [Seg; 3] {
        let one = self.a + self.b + self.c;
        let start = (one, self.d);
        let end = (one + self.arc, self.d + self.arc);
        let (sin, cos) = self.first.sin_cos();
        let (sin2, cos2) = self.last.sin_cos();
        let k = self.radius * self.k;
        [
            Seg {
                to: start,
                c1: (self.a, 0.),
                c2: (self.a + self.b, 0.),
            },
            Seg {
                to: end,
                c1: (start.0 + k * cos, start.1 + k * sin),
                c2: (end.0 - k * cos2, end.1 - k * sin2),
            },
            Seg {
                to: (self.p, self.p),
                c1: (end.0 + self.d, end.1 + self.c),
                c2: (end.0 + self.d, end.1 + self.b + self.c),
            },
        ]
    }
}

/// The box's outline the geometry above builds, once.
fn corner() -> &'static Corner {
    static CORNER: OnceLock<Corner> = OnceLock::new();
    CORNER.get_or_init(|| Corner::new(RADIUS))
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
    let corner = Corner::new(radius);
    let start = (half - corner.p, -half);
    let turn = |turns: usize, (x, y): (f32, f32)| match turns {
        0 => (x, y),
        1 => (-y, x),
        2 => (-x, -y),
        _ => (y, -x),
    };
    let mut points = Vec::with_capacity(4 * (2 * CUBIC_STEPS + ARC_STEPS) + 1);
    points.push(start);
    for turns in 0..4 {
        let mut from = (0., 0.);
        for (i, seg) in corner.segments().into_iter().enumerate() {
            let steps = if i == 1 { ARC_STEPS } else { CUBIC_STEPS };
            let at = |(x, y): (f32, f32)| turn(turns, (start.0 + x, start.1 + y));
            let (a, b, c, d) = (at(from), at(seg.c1), at(seg.c2), at(seg.to));
            for step in 1..=steps {
                points.push(cubic(a, b, c, d, step as f32 / steps as f32));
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
    let corner = corner();
    let start = half - corner.p;
    if x.abs() <= start {
        half
    } else {
        half - profile(corner, (x.abs() - start).min(corner.p))
    }
}

/// How far from the top edge the corner's curve has come `u` past its start.
fn profile(corner: &Corner, u: f32) -> f32 {
    if u <= 0. {
        return 0.;
    }
    let one = corner.a + corner.b + corner.c;
    if u >= corner.p {
        return corner.p;
    }
    if u <= one {
        let t = solve(u, 0., corner.a, corner.a + corner.b, one);
        mix(0., 0., 0., corner.d, t)
    } else if u <= one + corner.arc {
        let ox = one - corner.radius * corner.first.sin();
        let oy = corner.d + corner.radius * corner.first.cos();
        let phi = ((u - ox) / corner.radius).clamp(-1., 1.).asin();
        oy - corner.radius * phi.cos()
    } else {
        let (x0, y0) = (one + corner.arc, corner.d + corner.arc);
        let t = solve(u, x0, x0 + corner.d, x0 + corner.d, corner.p);
        mix(y0, y0 + corner.c, y0 + corner.b + corner.c, corner.p, t)
    }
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
    let points = hairline_outline();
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
        Piece::Whole((x0, y0, x1, y1)) => {
            let corner = point(px(center.0 + x0), px(center.1 + y0));
            let bounds = Bounds::new(corner, size(px(x1 - x0), px(y1 - y0)));
            window.paint_quad(gpui::fill(bounds, color));
        }
        Piece::Cut(points) => fill(&points, color, center, window),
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
    fn the_corner_is_the_source_s_continuous_one() {
        let half = BOX / 2.;
        let reach = (1. + SMOOTHING) * RADIUS;
        assert!(
            (drop(half) - (half - reach)).abs() < 1e-3,
            "the side closes"
        );
        assert!(
            (drop(half - reach) - half).abs() < 1e-3,
            "the curve starts there"
        );
        assert!(drop(half - reach + 0.5) < half, "the curve has begun");
        assert!(drop(half) < half - RADIUS, "a circle would keep the side");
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
}
