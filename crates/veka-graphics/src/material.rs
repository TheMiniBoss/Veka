//! Veka Material System: graphic materials that read what is drawn behind them.
//!
//! A material is a shader and its settings. Capture of the backdrop, shapes, SDF fusion and groups are
//! shared by every material. The list of materials is closed ([`MaterialKind`]): every renderer (wgpu,
//! Unreal, Unity) knows how to draw each of them.
//!
//! Lengths are in logical points.

use veka_foundation::{Color, Point};

use crate::Shape;
use crate::draw_list::{GlassShape, MAX_GLASS_SHAPES};

/// A material placed behind a view, with its shapes (one, or the members of a group).
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialEffect {
    pub kind: MaterialKind,
    /// Fusion of the shapes of a group (smooth minimum), in points.
    pub smoothness: f32,
    /// The shapes of a group; `count == 0`: the shape of the command.
    pub shapes: [GlassShape; MAX_GLASS_SHAPES],
    pub count: u8,
    /// Reduced quality: fewer texture reads.
    pub low_quality: bool,
}

impl MaterialEffect {
    pub fn new(kind: MaterialKind) -> Self {
        Self {
            kind,
            smoothness: 0.0,
            shapes: [GlassShape {
                shape: Shape::Rectangle,
                rect: veka_foundation::Rect::ZERO,
            }; MAX_GLASS_SHAPES],
            count: 0,
            low_quality: false,
        }
    }

    /// The shapes of the material: those of the group, otherwise `(shape, rect)` of the command.
    pub fn shapes_or(&self, shape: Shape, rect: veka_foundation::Rect) -> Vec<GlassShape> {
        if self.count == 0 {
            vec![GlassShape { shape, rect }]
        } else {
            self.shapes[..(self.count as usize).min(MAX_GLASS_SHAPES)].to_vec()
        }
    }

    /// Blur of what is seen through, in points.
    pub fn blur(&self) -> f32 {
        match &self.kind {
            MaterialKind::AbstractWaves(w) => w.blur.max(0.0),
        }
    }

    /// How far the material reads around its shapes, in points.
    pub fn reach(&self) -> f32 {
        match &self.kind {
            MaterialKind::AbstractWaves(w) => w.reach(&self.shapes_or(Shape::Rectangle, Default::default())),
        }
    }
}

/// The materials Veka knows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum MaterialKind {
    /// Abstract Waves: a translucent, refractive, undulating matter (reference: Flow 6.0).
    AbstractWaves(AbstractWavesMaterial),
}

/// Settings of an Abstract Waves surface. The wave field itself is shared by the whole window
/// ([`WaveField`] in the draw list), so that waves stay continuous from one surface to another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AbstractWavesMaterial {
    /// Height of the waves, from 0 to 1 (0.65 in the prototype).
    pub amplitude: f32,
    /// Size of the waves, in points (81).
    pub wave_size: f32,
    /// Speed of the field: 1 normal, 0 frozen.
    pub speed: f32,
    /// Relief of this surface (the prototype gives each surface its own, from 0.44 to 1.22).
    pub intensity: f32,
    /// Displacement of the background by the relief, in points per unit of slope (26).
    pub refraction: f32,
    /// Separation of colors by the relief (1.9). Scaled by `chroma`, as in the prototype.
    pub dispersion: f32,
    /// Specular highlights and rim, from 0 to 1.
    pub highlight: f32,
    /// The three colors of the spectrum (already resolved by Colora).
    pub spectrum: [Color; 3],
    /// How colored the surface is: 0 neutral, 1 full spectrum (animated by the UI on focus).
    pub chroma: f32,
    /// Magnifying lens (the slider thumb of the prototype), from 0 to 1.
    pub magnification: f32,
    /// Slight blur of what is seen through, in points (0 in the prototype).
    pub blur: f32,
    /// Deformation from the surface being stretched, from -1 to 1.
    pub strain: f32,
    /// Light environment: 0 dark, 1 light (the neutral tone mixed into the surface).
    pub light: f32,
}

impl AbstractWavesMaterial {
    /// The historical palette of the prototype.
    pub const ORIGINAL: [Color; 3] = [
        Color::rgb(1.0, 0x32 as f32 / 255.0, 0x76 as f32 / 255.0),
        Color::rgb(0xB3 as f32 / 255.0, 0x4B as f32 / 255.0, 0xDD as f32 / 255.0),
        Color::rgb(0x52 as f32 / 255.0, 0x6D as f32 / 255.0, 1.0),
    ];

    /// How far the surface reads around its shapes, in points.
    fn reach(&self, shapes: &[GlassShape]) -> f32 {
        let size = shapes
            .iter()
            .map(|s| s.rect.width().max(s.rect.height()))
            .fold(0.0f32, f32::max);
        // Steepest slope of the relief ≈ 1.5: refraction, reflection (29 + an offset of 28) and lens.
        self.refraction.abs() * 1.6 * (1.0 + 0.32 * self.magnification.max(0.0))
            + 72.0
            + 0.12 * size * self.magnification.max(0.0)
            + self.blur.max(0.0) * 2.0
    }
}

impl Default for AbstractWavesMaterial {
    fn default() -> Self {
        Self {
            amplitude: 0.65,
            wave_size: 81.0,
            speed: 1.0,
            intensity: 1.0,
            refraction: 26.0,
            dispersion: 1.9,
            highlight: 1.0,
            spectrum: Self::ORIGINAL,
            chroma: 1.0,
            magnification: 0.0,
            blur: 0.0,
            strain: 0.0,
            light: 0.0,
        }
    }
}

/// The wave field shared by every Abstract Waves surface of a window, in window points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaveField {
    /// Time of the field, in seconds.
    pub time: f32,
    /// A press dents the field under the pointer ([`crate::DrawList::pointer`]), from 0 to 1.
    pub pressure: f32,
    /// Origin of the last pulse (a ring that spreads out from an interaction).
    pub pulse_origin: Point,
    /// Age of the last pulse, in seconds (large: no pulse).
    pub pulse_age: f32,
    /// A surface of the list animates the field: the host must draw new frames.
    pub animated: bool,
}

impl Default for WaveField {
    fn default() -> Self {
        Self {
            time: 0.0,
            pressure: 0.0,
            pulse_origin: Point::ZERO,
            pulse_age: 10.0,
            animated: false,
        }
    }
}
