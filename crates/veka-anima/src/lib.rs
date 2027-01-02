//! # Veka Anima
//!
//! Everything that moves: curves (*ease*, cubic Bézier, analytic springs), the [`Animation`] spec, the
//! [`Animator`] that moves a list of values forward and the [`Transition`]s in and out. The time always comes
//! from the caller: no system call.

mod animation;
mod animator;
mod curve;
mod data;
mod spring;
mod timeline;
mod transition;

pub use animation::{Animation, Curve, Repeat};
pub use animator::{Animator, Sample};
pub use curve::{cubic_bezier, ease};
pub use data::{AnimatableData, AnimatableReader};
pub use spring::{SpringParams, spring_at};
pub use timeline::{Keyframe, Playback, Timeline, TimelineEvent, Track};
pub use transition::{Edge, Transition, TransitionEffect, TransitionFrame, zoom_source};

/// The seconds elapsed since `start` (the time of animations).
pub fn seconds(now: veka_foundation::Instant) -> f64 {
    now.0 as f64 * 1e-9
}
