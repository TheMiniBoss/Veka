//! # Veka Colora
//!
//! Everything that colors a view: color spaces (Oklab), gradients, theme tokens, themes and color
//! adjustments. Without any system call.

mod metrics;
mod paint;
mod sample;
mod space;
mod theme;
pub use metrics::{DurationToken, Radius, Spacing, Thickness};

pub use paint::{
    AngularGradient, EllipticalGradient, Gradient, Hierarchy, Ink, LinearGradient, MeshGradient, MeshPoint,
    Paint, RadialGradient, Stop, Token, UnitPoint,
};
pub use sample::{mesh_image, mesh_key, ramp, ramp_key};
pub use space::{
    ColorSpace, OkLch, Oklab, from_space, lerp_in_space, linear_to_oklab, mix, oklab_to_linear, to_space,
};
pub use theme::{
    ColorAdjust, ColorMatrix, ControlState, Palette, Theme, ThemeColor, UNKNOWN, control_target,
    control_tokens, default_color, default_tokens,
};
pub use veka_foundation::{Color, ColorScheme};
