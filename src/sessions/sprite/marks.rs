//! The marks GhosttyEXTREME draws around its critter, in its 34-point canvas and clipped to the box.

use gpui::{Hsla, Window};

use super::Mood;
use super::art;
use super::clip;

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

/// Paints `marks` about `center`, as the source clips them to the box's continuous corners.
pub(super) fn draw(marks: &[Mark], center: (f32, f32), window: &mut Window) {
    for mark in marks {
        let (x, y) = origin(mark, center);
        clip::paint(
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

#[cfg(test)]
mod tests {
    use super::*;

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
