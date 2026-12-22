//! `.ambient_background()`: a slow, soft mesh of the app's spectrum behind the content (Veka Guidelines,
//! « Color and life »). The color sits behind the interface, and the Abstract Waves surfaces over it bend
//! it, instead of painting every control.

use std::f32::consts::TAU;

use veka_colora::{MeshGradient, MeshPoint, Paint, Token, UnitPoint};
use veka_foundation::{Color, ColorScheme, Rect};
use veka_graphics::Shape;

use crate::env::{Environment, Vibrance};
use crate::primitive::{PaintCx, Primitive};

/// Periods of the drift, in seconds: slow enough to read as light, never as movement.
const DRIFT_X: f32 = 37.0;
const DRIFT_Y: f32 = 53.0;

/// The ambient background of a view (see [`crate::Element::ambient_background`]).
#[derive(Clone, Debug, PartialEq)]
pub struct AmbientBackground;

/// How much of the spectrum shows over the window background, in this environment (0: nothing).
pub fn ambient_amount(env: &Environment) -> f32 {
    let dark = env.color_scheme == ColorScheme::Dark;
    let amount = match env.vibrance {
        Vibrance::Calm => 0.0,
        Vibrance::Balanced => {
            if dark {
                0.20
            } else {
                0.16
            }
        }
        Vibrance::Vivid => {
            if dark {
                0.40
            } else {
                0.32
            }
        }
    };
    if env.window.active { amount } else { amount * 0.45 }
}

/// The mesh of the ambient background at time `t` (seconds), or `None` when it shows nothing.
pub fn ambient_mesh(env: &Environment, t: f32) -> Option<MeshGradient> {
    let amount = ambient_amount(env);
    if amount <= 0.0 || env.reduce_transparency {
        return None;
    }
    let base = env.resolve(&Paint::from(Token::WindowBackground)).average();
    let [a, b, c] = super::waves_controls::control_matter(env).resolve_spectrum(env);
    let tint = |color: Color, k: f32| env.adjusted(base.mix(color, (amount * k).min(1.0)));
    let (sx, sy) = ((t * TAU / DRIFT_X).sin(), (t * TAU / DRIFT_Y).cos());
    let at = |x: f32, y: f32| UnitPoint::new(x, y);
    // Colored corners, a quieter middle that drifts, edges that follow it a little.
    let points = [
        (at(0.0, 0.0), tint(a, 1.0)),
        (at(0.5 + 0.08 * sx, 0.0), tint(b, 0.55)),
        (at(1.0, 0.0), tint(c, 0.9)),
        (at(0.0, 0.5 + 0.08 * sy), tint(c, 0.5)),
        (at(0.5 + 0.18 * sx, 0.5 + 0.14 * sy), tint(b, 0.35)),
        (at(1.0, 0.5 - 0.08 * sy), tint(a, 0.5)),
        (at(0.0, 1.0), tint(b, 0.8)),
        (at(0.5 - 0.08 * sx, 1.0), tint(a, 0.45)),
        (at(1.0, 1.0), tint(c, 1.0)),
    ];
    Some(MeshGradient {
        width: 3,
        height: 3,
        points: points
            .into_iter()
            .map(|(position, color)| MeshPoint {
                position,
                ink: color.into(),
            })
            .collect(),
        smooth: true,
        space: veka_colora::ColorSpace::default(),
    })
}

impl Primitive for AmbientBackground {
    fn name(&self) -> &'static str {
        "ambientBackground"
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let env = cx.env().clone();
        let drifts = !env.reduces_motion();
        let t = if drifts { cx.list().waves.time } else { 0.0 };
        if let Some(mesh) = ambient_mesh(&env, t) {
            cx.list().fill(Shape::Rectangle, rect, Paint::Mesh(mesh));
            // Only the active window keeps drifting: an inactive one stays still and costs nothing.
            // The drift is far too slow to need every frame: the surface paints it again a few times a
            // second (`Surface::next_frame_delay`).
            if drifts && env.window.active {
                cx.list().waves.drifting = true;
            }
        }
        cx.paint_children();
    }
}
