//! The pet's rig: parts in layers of one color, each a mask gpui draws with a matrix of its own. Ely's table is `rig_ely`, the nai's `rig_nai`.

use gpui::{
    App, Bounds, Hsla, Pixels, Point, ScaledPixels, SharedString, TransformationMatrix, Window,
    point, px, radians, rgb, size,
};

use super::look::{Eyes, Mark, Mouth, Pose};

/// A point or a shift in the window's device pixels.
pub(super) type Device = (f32, f32);

/// How a layer moves.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Bone {
    /// Her neck and collar, which stay on the edge as her head bobs.
    Body,
    /// Bobs, and turns with her head.
    Head,
    /// An open eye's lid and lash, which a blink squashes; left is 0.
    Lid(usize),
    /// An open eye, which looks about as well.
    Iris(usize),
    Arc(usize),
    Lines,
    Brows,
    Blush,
    Mouth(Mouth),
    Lock(usize),
    Ahoge,
    /// Holds the edge; taps.
    Hand(usize),
    Mark(Mark),
}

/// A layer: its name, color and opacity, its box in the icon's units, the point it turns and grows about, how it moves, and its shapes.
pub(super) struct Part {
    pub(super) name: &'static str,
    pub color: u32,
    pub alpha: f32,
    pub frame: [f32; 4],
    pub pivot: (f32, f32),
    pub bone: Bone,
    pub shapes: &'static str,
}

/// Every layer, back to front, each rig's table holds.
pub(super) type Parts = &'static [Part];

/// The rig of one character: its layers, its box in the icon's units, the point its head turns about, and how much of the look's motion its box applies.
pub struct Rig {
    name: &'static str,
    layers: Vec<(&'static Part, SharedString, Vec<u8>)>,
    view: [f32; 4],
    head_pivot: (f32, f32),
    /// How much of the look's motion, tuned for Ely's box, this rig's box applies.
    motion: f32,
    /// How much of the look's hop this rig takes, for a body that ends short of the edge it must cover.
    hop: f32,
    /// The face a drawing with a single expression wears whatever the pose asks.
    face: Option<(Eyes, Mouth)>,
}

impl Rig {
    /// Ely, rigged as the films rig her.
    pub fn new() -> Self {
        Self::table(
            "ely",
            "Ely",
            super::rig_ely::PARTS,
            super::rig_ely::VIEW,
            super::rig_ely::HEAD_PIVOT,
            1.0,
            None,
        )
    }

    /// The nai, from its own drawn parts.
    pub fn nai() -> Self {
        // Its body ends 50 of the look's units below the edge, where the look lifts 52.
        Self::table(
            "nai",
            "the nai",
            super::rig_nai::PARTS,
            super::rig_nai::VIEW,
            super::rig_nai::HEAD_PIVOT,
            0.9,
            Some((Eyes::Arcs, Mouth::Grin)),
        )
    }

    fn table(
        slug: &'static str,
        name: &'static str,
        parts: Parts,
        view: [f32; 4],
        head_pivot: (f32, f32),
        hop: f32,
        face: Option<(Eyes, Mouth)>,
    ) -> Self {
        let layers = (parts.iter())
            .map(|part| {
                let key = format!("pet-{slug}/{}.svg", part.name).into();
                (part, key, svg(part).into_bytes())
            })
            .collect();
        Self {
            name,
            layers,
            motion: view[2] / super::rig_ely::VIEW[2],
            hop,
            face,
            view,
            head_pivot,
        }
    }

    /// Draws her in `pose`, the head's box from `origin`.
    pub fn paint(&self, origin: Point<Pixels>, pose: &Pose, window: &mut Window, cx: &App) {
        // A single-expression drawing wears its face whatever the mood asks, both arcs opening together.
        let face = match self.face {
            Some((eyes, mouth)) => Face {
                eyes,
                mouth,
                open: [pose.open[0].min(pose.open[1]); 2],
            },
            None => Face {
                eyes: pose.eyes,
                mouth: pose.mouth,
                open: pose.open,
            },
        };
        let scale = window.scale_factor();
        let unit = super::WIDTH / self.view[2];
        let (left, top) = (f32::from(origin.x), f32::from(origin.y));
        let view = self.view;
        let at = |(x, y): (f32, f32)| {
            let x = (left + (x - view[0]) * unit) * scale;
            (x, (top + (y - view[1]) * unit) * scale)
        };
        // The look's motion is in Ely's units; this rig's box applies its share.
        let by = |(x, y): (f32, f32)| {
            (
                x * unit * self.motion * scale,
                y * unit * self.motion * scale,
            )
        };
        let whole = shift(
            TransformationMatrix::unit(),
            by((pose.shake, -pose.lift * self.hop)),
        );
        let breath = shift(whole, by((0.0, -pose.bob * self.hop)));
        let head = turn(breath, at(self.head_pivot), pose.tilt);
        // Each layer's SVG rasterizes once per (path, size × scale × 2) into the window's atlas and is never evicted; the key is constant on one display, so a move across scale factors leaves at most one stale tile per layer.
        for (part, key, svg) in &self.layers {
            let Some((matrix, alpha)) = moved(part, pose, face, [whole, head], &at, &by) else {
                continue;
            };
            let [x, y, w, h] = part.frame;
            let bounds = Bounds::new(
                origin + point(px((x - view[0]) * unit), px((y - view[1]) * unit)),
                size(px(w * unit), px(h * unit)),
            );
            let color = Hsla::from(rgb(part.color)).opacity(part.alpha * alpha);
            let drawn =
                window.paint_svg(bounds, key.clone(), Some(svg.as_slice()), matrix, color, cx);
            if let Err(error) = drawn {
                log::error!(
                    "pet: {}'s {} does not draw: {error:#}",
                    self.name,
                    part.name
                );
            }
        }
    }
}

/// The eyes and mouth a rig shows, its own drawing's whatever the pose asks.
#[derive(Clone, Copy)]
struct Face {
    eyes: Eyes,
    mouth: Mouth,
    /// Each eye's height, left then right.
    open: [f32; 2],
}

/// Where `part` stands in `pose`, and its opacity; none while the pose hides it.
fn moved(
    part: &Part,
    pose: &Pose,
    face: Face,
    [whole, head]: [TransformationMatrix; 2],
    at: &impl Fn((f32, f32)) -> Device,
    by: &impl Fn((f32, f32)) -> Device,
) -> Option<(TransformationMatrix, f32)> {
    let pivot = at(part.pivot);
    let open = |side: usize| face.eyes == Eyes::Open || (face.eyes == Eyes::Wink && side == 1);
    let shut = |side: usize| face.eyes == Eyes::Arcs || (face.eyes == Eyes::Wink && side == 0);
    let squash = |side: usize, wide: f32| grow(head, pivot, (wide, wide * face.open[side]));
    Some(match part.bone {
        Bone::Body => (whole, 1.0),
        Bone::Head => (head, 1.0),
        Bone::Lid(side) if open(side) => (squash(side, pose.wide), 1.0),
        Bone::Iris(side) if open(side) => (shift(squash(side, pose.wide), by(pose.look)), 1.0),
        Bone::Arc(side) if shut(side) => (squash(side, 1.0), 1.0),
        Bone::Lines if face.eyes == Eyes::Lines => (head, 1.0),
        Bone::Brows if pose.brows > 0.0 => (head, pose.brows),
        Bone::Blush => (head, 1.0 + 0.6 * pose.flush),
        Bone::Mouth(mouth) if mouth == face.mouth => (grow(head, pivot, (pose.pop, pose.pop)), 1.0),
        Bone::Lock(side) => {
            let sway = if side == 0 { pose.sway } else { -pose.sway };
            (turn(head, pivot, sway), 1.0)
        }
        Bone::Ahoge => (turn(head, pivot, pose.ahoge), 1.0),
        Bone::Hand(side) => (shift(whole, by((0.0, pose.hands[side]))), 1.0),
        Bone::Mark(mark) => {
            let &(_, motion) = pose.marks.iter().find(|(shown, _)| *shown == mark)?;
            let moved = shift(head, by(motion.at));
            let turned = turn(moved, pivot, motion.turn);
            (
                grow(turned, pivot, (motion.scale, motion.scale)),
                motion.alpha,
            )
        }
        _ => return None,
    })
}

fn shift(matrix: TransformationMatrix, (x, y): Device) -> TransformationMatrix {
    matrix.translate(point(ScaledPixels(x), ScaledPixels(y)))
}

/// `matrix`, after a turn of `degrees` clockwise about `pivot`.
fn turn(matrix: TransformationMatrix, pivot: Device, degrees: f32) -> TransformationMatrix {
    let turned = shift(matrix, pivot).rotate(radians(degrees.to_radians()));
    shift(turned, (-pivot.0, -pivot.1))
}

/// `matrix`, after a growth by `(x, y)` about `pivot`.
fn grow(matrix: TransformationMatrix, pivot: Device, (x, y): (f32, f32)) -> TransformationMatrix {
    shift(shift(matrix, pivot).scale(size(x, y)), (-pivot.0, -pivot.1))
}

/// The SVG of `part`: its shapes in its box.
pub(super) fn svg(part: &Part) -> String {
    let [x, y, w, h] = part.frame;
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x} {y} {w} {h}" width="{w}" height="{h}">{}</svg>"#,
        part.shapes
    )
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use resvg::usvg;

    use super::*;
    use crate::pet::rig_ely::PARTS as ELY;
    use crate::pet::rig_ely::VIEW as ELY_VIEW;
    use crate::pet::rig_nai::{PARTS as NAI, VIEW as NAI_VIEW};

    #[test]
    fn every_layer_parses_and_stays_in_its_box() {
        for (parts, _) in [(ELY, 0.0), (NAI, 0.0)] {
            let mut names = HashSet::new();
            for part in parts {
                assert!(names.insert(part.name), "{} twice", part.name);
                let tree = usvg::Tree::from_str(&svg(part), &usvg::Options::default())
                    .unwrap_or_else(|error| panic!("{}: {error}", part.name));
                let drawn = tree.root().abs_stroke_bounding_box();
                let [_, _, width, height] = part.frame;
                assert!(
                    drawn.left() >= 0.0
                        && drawn.top() >= 0.0
                        && drawn.right() <= width
                        && drawn.bottom() <= height,
                    "{}: {drawn:?} spills out of {width} by {height}",
                    part.name
                );
            }
        }
    }

    /// The highest `lift + bob` the look asks of a rig, in the pose's units.
    fn highest_hop() -> f32 {
        use crate::pet::look::{Mood, pose};
        let moods = [
            Mood::Calm,
            Mood::Done,
            Mood::Working,
            Mood::Error,
            Mood::Waiting,
        ];
        let mut highest = 0.0_f32;
        for mood in moods {
            for held in (0..130).map(|step| f64::from(step) * 0.02) {
                for petted in [None]
                    .into_iter()
                    .chain((0..31).map(|step| Some(f64::from(step) * 0.02)))
                {
                    let pose = pose(mood, held, 10.0, petted);
                    highest = highest.max(pose.lift + pose.bob);
                }
            }
        }
        assert!(
            highest > 40.0,
            "a press inside a hop lifts her {highest} units"
        );
        highest
    }

    #[test]
    fn her_body_runs_below_the_edge_at_her_highest_hop() {
        let highest = highest_hop();
        // Ely's collar and back hair, and the nai's body, carry the figure's bottom.
        let edge = ELY_VIEW[1] + ELY_VIEW[3];
        for name in ["collar", "hair-back"] {
            let part = ELY.iter().find(|part| part.name == name).expect(name);
            let bottom = part.frame[1] + part.frame[3] - highest;
            assert!(
                bottom > edge,
                "{name} ends at {bottom}, above the edge at {edge}"
            );
        }
        let edge = NAI_VIEW[1] + NAI_VIEW[3];
        let motion = NAI_VIEW[2] / ELY_VIEW[2];
        let hop = Rig::nai().hop;
        let part = NAI.iter().find(|part| part.name == "body").expect("body");
        let bottom = part.frame[1] + part.frame[3] - highest * motion * hop;
        assert!(
            bottom > edge,
            "the nai's body ends at {bottom}, above the edge at {edge}"
        );
    }

    #[test]
    fn the_room_above_each_drawing_holds_her_highest_hop() {
        let highest = highest_hop();
        let rigs = [
            ("Ely", ELY, ELY_VIEW, 1.0, 1.0),
            ("the nai", NAI, NAI_VIEW, 2.5, 0.9),
        ];
        for (name, parts, view, motion, hop) in rigs {
            let top = (parts.iter())
                .map(|part| part.frame[1])
                .fold(f32::MAX, f32::min);
            // The window's room above her box, and the drawing's own space above its top part, in the icon's units.
            let unit = super::super::WIDTH / view[2];
            let room = (top - view[1]) + super::super::ROOM / unit;
            let lift = highest * hop * motion;
            assert!(
                room >= lift,
                "{name} has {room} units above her top part, and hops {lift} of them"
            );
        }
    }

    #[test]
    fn she_is_drawn_from_every_part_the_icon_gives_her() {
        let named = |parts: Parts, name: &str| parts.iter().any(|part| part.name == name);
        for name in [
            "hair-back",
            "skin",
            "bangs",
            "ahoge",
            "lock-l",
            "lock-r",
            "hand-l",
            "hand-r",
        ] {
            assert!(named(ELY, name), "{name}");
        }
        for name in [
            "head",
            "body",
            "belly",
            "shoulder-l",
            "shoulder-r",
            "arm-l",
            "arm-r",
            "hand-l",
            "hand-r",
        ] {
            assert!(named(NAI, name), "{name}");
        }
        let marks = [
            Mark::Bang,
            Mark::Z1,
            Mark::Z2,
            Mark::Heart,
            Mark::SparkleLeft,
            Mark::SparkleRight,
            Mark::Drop,
        ];
        for mark in marks {
            assert!(
                ELY.iter().any(|part| part.bone == Bone::Mark(mark)),
                "{mark:?}"
            );
        }
    }
}
