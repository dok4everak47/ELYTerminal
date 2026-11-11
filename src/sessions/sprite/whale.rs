//! The whale maid a DeepSeek session shows: the owner's sprite, floating, hopping and shaking by mood.

use std::{
    sync::{Arc, OnceLock},
    time::Duration,
};

use gpui::{
    AnyElement, App, Bounds, Corners, Image, ImageFormat, IntoElement, ParentElement, Pixels,
    RenderImage, Styled, Window, canvas, div, point, px, size,
};

use super::{BOX, Mood, clip, marks};

/// The owner's drawing, its black ground cut away and trimmed to the figure.
const PNG: &[u8] = include_bytes!("../../../assets/agents/whale-maid.png");

/// Her box, larger than a critter's so the drawing reads at a glance.
const SIZE: f32 = 56.;

/// Her height in the box; the width follows the drawing.
const HEIGHT: f32 = 45.5;

/// Her motion's scale from a critter's 24-point box.
const SCALE: f32 = SIZE / BOX;

/// How often her motion steps, so she moves even while idle.
pub(super) const STEP: Duration = Duration::from_millis(80);

/// Her rest, a quarter point below the box's middle, so a hop stays inside it.
const BASE: f32 = 0.25;

const TAU: f32 = std::f32::consts::TAU;

/// The sprite, decoded once for every session that shows her.
fn sprite(cx: &App) -> &'static Arc<RenderImage> {
    static SPRITE: OnceLock<Arc<RenderImage>> = OnceLock::new();
    SPRITE.get_or_init(|| {
        Image::from_bytes(ImageFormat::Png, PNG.to_vec())
            .to_image_data(cx.svg_renderer())
            .expect("sessions: the embedded whale maid PNG failed to decode")
    })
}

/// `mood`'s pose `elapsed` after it began: her offset and squash in the box.
fn pose(mood: Mood, elapsed: Duration) -> (f32, f32, f32, f32) {
    let t = (elapsed.as_secs_f64() % 3600.) as f32;
    let breath = wave(t, 4.8);
    let tick = (elapsed.as_millis() / STEP.as_millis()) as u64;
    match mood {
        Mood::Idle => (
            0.5 * wave(t, 7.2),
            BASE + 1.2 * breath,
            1. - 0.012 * breath,
            1. + 0.025 * breath,
        ),
        Mood::Thinking => (
            0.3 * wave(t, 5.6),
            BASE + 0.9 * breath,
            1.,
            1. + 0.02 * breath,
        ),
        Mood::Reading => (1.1 * wave(t, 3.6), BASE + 0.2 * breath, 1., 1.),
        Mood::Editing => {
            let dx = match tick % 4 {
                1 => 0.5,
                3 => -0.5,
                _ => 0.,
            };
            (
                dx,
                BASE - if !tick.is_multiple_of(2) { 0.7 } else { 0. },
                1.,
                1.,
            )
        }
        Mood::Running => (0., BASE - if tick % 6 < 3 { 1.8 } else { 0. }, 1., 1.),
        Mood::Waiting => (0., BASE - if tick % 32 < 4 { 2. } else { 0. }, 1., 1.),
        Mood::Celebrating => (
            if tick % 4 < 2 { 0.8 } else { -0.8 },
            BASE - if tick % 8 < 4 { 2. } else { 0. },
            1.,
            1.,
        ),
        Mood::Failed => {
            let shake = tick % 40 < 6;
            let dx = if !shake {
                0.
            } else if tick.is_multiple_of(2) {
                -1.
            } else {
                1.
            };
            (dx, BASE, 1., 1.)
        }
    }
}

/// `t`'s place in a sine of `period` seconds, folded first so a long idle stays fine.
fn wave(t: f32, period: f32) -> f32 {
    ((t % period) / period * TAU).sin()
}

/// The whale maid in `mood`, `elapsed` after it began.
pub(super) fn avatar(mood: Mood, elapsed: Duration, still: bool, cx: &App) -> AnyElement {
    let frame = if still { 0 } else { mood.frame(elapsed) };
    let marks = if still {
        Vec::new()
    } else {
        marks::marks(mood, frame)
    };
    let (dx, dy, sx, sy) = if still {
        (0., 0., 1., 1.)
    } else {
        let (dx, dy, sx, sy) = pose(mood, elapsed);
        (dx * SCALE, dy * SCALE, sx, sy)
    };
    let image = Arc::clone(sprite(cx));
    let paint = move |bounds: Bounds<Pixels>, (): (), window: &mut Window, _: &mut App| {
        let pixels = image.size(0);
        let aspect = pixels.width.0 as f32 / pixels.height.0.max(1) as f32;
        let center = (
            f32::from(bounds.origin.x) + f32::from(bounds.size.width) / 2.,
            f32::from(bounds.origin.y) + f32::from(bounds.size.height) / 2.,
        );
        let width = HEIGHT * aspect * sx;
        let height = HEIGHT * sy;
        let target = Bounds::new(
            point(
                px(center.0 - width / 2. + dx),
                px(center.1 - height / 2. + dy),
            ),
            size(px(width), px(height)),
        );
        clip::ground_of(center, SIZE / 2., window);
        if let Err(error) = window.paint_image(
            bounds,
            target,
            Corners::all(px(0.)),
            Arc::clone(&image),
            0,
            false,
        ) {
            log::error!("sessions: the whale maid failed to paint: {error}");
        }
        marks::draw(&marks, center, window);
        clip::hairline_of(center, SIZE / 2., window);
    };
    div()
        .size(px(SIZE))
        .flex_none()
        .overflow_hidden()
        .child(canvas(|_, _, _| (), paint).size_full())
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::term::Agent;

    const MOODS: [Mood; 8] = [
        Mood::Idle,
        Mood::Thinking,
        Mood::Reading,
        Mood::Editing,
        Mood::Running,
        Mood::Waiting,
        Mood::Celebrating,
        Mood::Failed,
    ];

    #[test]
    fn the_whale_maid_is_an_embedded_rgba_png() {
        assert_eq!(&PNG[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&PNG[12..16], b"IHDR");
        let width = u32::from_be_bytes(PNG[16..20].try_into().unwrap());
        let height = u32::from_be_bytes(PNG[20..24].try_into().unwrap());
        assert_eq!((width, height), (71, 80));
        assert_eq!(PNG[25], 6, "the drawing must be RGBA");
    }

    #[test]
    fn she_is_drawn_larger_than_a_critter() {
        assert_eq!(SIZE, 56.);
        assert_eq!(HEIGHT, 45.5);
    }

    #[test]
    fn every_pose_stays_inside_her_box() {
        let aspect = 71. / 80.;
        for mood in MOODS {
            let mut at = Duration::ZERO;
            for _ in 0..240 {
                let (dx, dy, sx, sy) = pose(mood, at);
                let (dx, dy) = (dx * SCALE, dy * SCALE);
                let half_width = HEIGHT * aspect * sx / 2.;
                let half_height = HEIGHT * sy / 2.;
                let left = SIZE / 2. + dx - half_width;
                let right = SIZE / 2. + dx + half_width;
                let top = SIZE / 2. + dy - half_height;
                let bottom = SIZE / 2. + dy + half_height;
                assert!(
                    left >= 0. && top >= 0. && right <= SIZE && bottom <= SIZE,
                    "{mood:?} at {at:?}: {left}..{right} by {top}..{bottom}"
                );
                at += STEP;
            }
        }
    }

    #[test]
    fn she_moves_in_every_mood() {
        for mood in MOODS {
            let mut at = Duration::ZERO;
            let mut pose_now = pose(mood, at);
            let mut moved = false;
            for _ in 0..40 {
                at += STEP;
                let next = pose(mood, at);
                moved |= next != pose_now;
                pose_now = next;
            }
            assert!(moved, "{mood:?} stands still");
        }
    }

    #[test]
    fn a_deepseek_session_keeps_her_moving_while_idle() {
        for mood in MOODS {
            assert_eq!(
                super::super::step(Agent::DeepSeek, mood, Duration::ZERO),
                Some(STEP),
                "{mood:?}"
            );
        }
    }
}
