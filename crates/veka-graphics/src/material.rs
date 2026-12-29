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
    /// Height of the waves: 2 by default, 0.65 in the prototype.
    pub amplitude: f32,
    /// Size of the waves, in points (81).
    pub wave_size: f32,
    /// Speed of the field: 1 normal, 0 frozen.
    pub speed: f32,
    /// Relief of this surface (the prototype gives each surface its own, from 0.44 to 1.22).
    pub intensity: f32,
    /// Displacement of the background by the relief, in points per unit of slope (26).
    pub refraction: f32,
    /// Separation of colors by the relief (8; 1.9 in the prototype). Scaled by `chroma`, as in the prototype.
    pub dispersion: f32,
    /// Specular highlights and rim, from 0 to 1.
    pub highlight: f32,
    /// The three colors of the spectrum (already resolved by Colora).
    pub spectrum: [Color; 3],
    /// How colored the surface is at rest: 0 neutral, 1 full spectrum.
    pub chroma: f32,
    /// Color that comes with focus ([`ChromaFocus`]); `None`: only `chroma`.
    pub focus: Option<ChromaFocus>,
    /// Presses dent the field and send pulses through this surface.
    pub interactive: bool,
    /// Magnifying lens (the slider thumb of the prototype), from 0 to 1.
    pub magnification: f32,
    /// Slight blur of what is seen through, in points (0 in the prototype).
    pub blur: f32,
    /// Deformation from the surface being stretched, from -1 to 1.
    pub strain: f32,
    /// Field time at which `strain` was measured: it relaxes from there (e^(−8t)).
    pub strain_since: f32,
    /// Light environment: 0 dark, 1 light (the neutral tone mixed into the surface).
    pub light: f32,
    /// Text lies on the surface (0 no, 1 yes, 2 a faint text such as a placeholder): what is seen through stays dark enough in dark mode, and light
    /// enough in light mode, for it to read, whatever is behind.
    pub legible: f32,
    /// The finer constants of the shader (relief, pulses, light, paint).
    pub tuning: WavesTuning,
}

/// The finer constants of Abstract Waves, as the Flow studio exposes them. The defaults are the Veka look,
/// tuned in the Abstract Waves Studio; [`WavesTuning::V6`] holds the Flow 6.0 prototype's. The values in
/// parentheses below are the prototype's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WavesTuning {
    /// Frequency of the waves (1: one wave per `wave_size`).
    pub frequency: f32,
    /// Bending of the waves (1).
    pub bend: f32,
    /// Height of the folds (1.45).
    pub fold_height: f32,
    /// Height of the fine fibers (0.12).
    pub fiber_height: f32,
    /// Frequency of the fibers along the waves (3.5).
    pub fiber_frequency: f32,
    /// Height of the bezel, the rounded edge (4.8).
    pub bezel_height: f32,
    /// Width of the bezel, in points (5.8).
    pub bezel_width: f32,
    /// Depth of the dent under a press (1).
    pub pressure: f32,
    /// Strength of the pulse ring (1).
    pub pulse: f32,
    /// Speed of the ring, in points per second (175).
    pub pulse_speed: f32,
    /// Width of the ring, in points (36).
    pub pulse_width: f32,
    /// Decay of the ring, per second (1.95).
    pub pulse_decay: f32,
    /// Strength of the reflection (1).
    pub reflection: f32,
    /// How far the reflection is taken, in points per unit of slope (29).
    pub reflection_offset: f32,
    /// Sharpness of the specular highlights (29).
    pub shininess: f32,
    /// Strength of the specular highlights (1).
    pub specular: f32,
    /// Strength of the rim (1).
    pub rim: f32,
    /// Shadow of the relief (0.13).
    pub shadow: f32,
    /// Strength of the spectrum's tint (1).
    pub tint: f32,
    /// Neutral veil over what is seen through (0.10).
    pub veil: f32,
    /// Clarity: 0 the full matter, 1 only what is seen through, refracted.
    pub clarity: f32,
    /// Strength of the lens of a magnifying surface (1).
    pub lens: f32,
    /// How far the edge bends what is beside it, in points, the same for every surface whatever its relief,
    /// its refraction or its opacity (0: no lens of its own). A large surface brings in what is right
    /// outside it; a small one (a button, a knob) bends its own inside, so that it keeps its shape.
    pub edge_refraction: f32,
    /// Width of that lens, in points (11; narrower on a small surface).
    pub edge_width: f32,
    /// How much the folds are seen by themselves, and not only by what they bend (0).
    pub fold_light: f32,
    /// The light on the edge (0: none): a thin even line, brighter at the top, with a darker hairline outside
    /// it in light mode, where a light alone does not show.
    pub edge_light: f32,
}

/// Under this half-height (points) a surface is small: its edge bends its inside. Above the second, it
/// brings in what is outside. In between (a menu growing out of its button) the lens turns over.
const EDGE_TURNS: (f32, f32) = (22.0, 32.0);

impl WavesTuning {
    /// The edge lens of a surface whose smallest shape is `half` points from edge to center: how far it
    /// reads at the very edge (outward when positive) and its width, in points.
    pub fn edge_lens(&self, half: f32) -> (f32, f32) {
        let width = self.edge_width.max(0.1).min((0.6 * half).max(0.1));
        let (from, to) = EDGE_TURNS;
        let t = ((half - from) / (to - from)).clamp(0.0, 1.0);
        let turn = 2.0 * t * t * (3.0 - 2.0 * t) - 1.0;
        (
            self.edge_refraction * turn * width / self.edge_width.max(0.1),
            width,
        )
    }

    /// The constants of the Flow 6.0 prototype.
    pub const V6: Self = Self {
        frequency: 1.0,
        bend: 1.0,
        fold_height: 1.45,
        fiber_height: 0.12,
        fiber_frequency: 3.5,
        bezel_height: 4.8,
        bezel_width: 5.8,
        pressure: 1.0,
        pulse: 1.0,
        pulse_speed: 175.0,
        pulse_width: 36.0,
        pulse_decay: 1.95,
        reflection: 1.0,
        reflection_offset: 29.0,
        shininess: 29.0,
        specular: 1.0,
        rim: 1.0,
        shadow: 0.13,
        tint: 1.0,
        veil: 0.10,
        clarity: 0.0,
        lens: 1.0,
        edge_refraction: 0.0,
        edge_width: 11.0,
        fold_light: 0.0,
        edge_light: 0.0,
    };
}

impl Default for WavesTuning {
    /// The Veka look, tuned in the Abstract Waves Studio from the prototype ([`WavesTuning::V6`]).
    fn default() -> Self {
        Self {
            frequency: 0.953,
            bend: 1.08,
            fold_height: 2.423,
            fiber_height: 0.173,
            fiber_frequency: 2.335,
            bezel_height: 16.0,
            bezel_width: 0.5,
            pressure: 0.714,
            pulse: 1.571,
            pulse_speed: 190.11,
            pulse_width: 39.929,
            pulse_decay: 10.0,
            reflection: 2.0,
            reflection_offset: 17.802,
            shininess: 58.865,
            specular: 0.387,
            rim: 0.799,
            shadow: 0.0,
            tint: 1.442,
            veil: 0.094,
            clarity: 0.0,
            lens: 4.0,
            edge_refraction: 9.0,
            edge_width: 11.0,
            fold_light: 1.0,
            edge_light: 1.0,
        }
    }
}

impl AbstractWavesMaterial {
    /// The settings of the Flow 6.0 prototype (the defaults are the Veka look, tuned from it).
    pub fn v6() -> Self {
        Self {
            amplitude: 0.65,
            speed: 1.0,
            refraction: 26.0,
            dispersion: 1.9,
            spectrum: Self::ORIGINAL,
            tuning: WavesTuning::V6,
            ..Self::default()
        }
    }

    /// The gradient of the Veka logo (#0A78FF, #12B4FF, #00F0D0), as on the website. The default.
    pub const VEKA: [Color; 3] = [
        Color::rgb(0x0A as f32 / 255.0, 0x78 as f32 / 255.0, 1.0),
        Color::rgb(0x12 as f32 / 255.0, 0xB4 as f32 / 255.0, 1.0),
        Color::rgb(0.0, 0xF0 as f32 / 255.0, 0xD0 as f32 / 255.0),
    ];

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
        // Steepest slope of the relief ≈ 1.5 (more with higher folds or bezels): refraction, reflection
        // (29 + an offset of 28) and lens.
        let t = &self.tuning;
        let slope = (t.fold_height.abs() / 1.45)
            .max(t.bezel_height.abs() / 4.8)
            .max(1.0);
        let lens = self.magnification.max(0.0) * t.lens.max(0.0);
        (self.refraction.abs() * 1.6 * (1.0 + 0.32 * lens) + t.reflection_offset.abs() * 1.5) * slope
            + 28.5
            + 0.12 * size * lens
            + self.blur.max(0.0) * 2.0
            + t.edge_refraction.abs() * 1.6
    }
}

impl Default for AbstractWavesMaterial {
    fn default() -> Self {
        Self {
            amplitude: 2.0,
            wave_size: 81.0,
            speed: 1.571,
            intensity: 1.0,
            refraction: 26.703,
            dispersion: 8.0,
            highlight: 1.0,
            spectrum: Self::VEKA,
            chroma: 1.0,
            focus: None,
            interactive: true,
            magnification: 0.0,
            blur: 0.0,
            strain: 0.0,
            strain_since: 0.0,
            light: 0.0,
            legible: 0.0,
            tuning: WavesTuning::default(),
        }
    }
}

/// Color that comes with focus: the surface takes the spectrum while it (or a child) has the keyboard
/// focus, or after a press inside it, and goes back to `chroma` otherwise. The renderer eases between the
/// two with the prototype's constant (1 − e^(−8t)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChromaFocus {
    /// Keyboard focus: value before the last change, value after it, and when it changed (field time).
    pub from: f32,
    pub to: f32,
    pub since: f32,
}

/// The wave field shared by every Abstract Waves surface of a window, in window points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaveField {
    /// Time of the field, in seconds.
    pub time: f32,
    /// How long the waves have stood still since the field began, in seconds: they flow with
    /// `time - paused`, so that they start again from where they stopped.
    pub paused: f32,
    /// A press dents the field under the pointer ([`crate::DrawList::pointer`]), from 0 to 1.
    pub pressure: f32,
    /// Origin of the last pulse (a ring that spreads out from an interaction).
    pub pulse_origin: Point,
    /// Age of the last pulse, in seconds (large: no pulse).
    pub pulse_age: f32,
    /// Origin of the pulse before it: a surface that held it fades out its focus color.
    pub previous_origin: Point,
    /// A surface of the list animates the field: the host must draw new frames.
    pub animated: bool,
    /// The waves of the list only flow, at rest: a picture every so often shows it, and the host need not draw at
    /// the display's rate.
    pub flowing: bool,
    /// Something of the list drifts so slowly (the ambient background) that a few frames a second
    /// show it: the host draws again after a short delay instead of every frame.
    pub drifting: bool,
    /// Field time until which a focus color is still easing: the host draws frames until then.
    pub settling_until: f32,
}

impl Default for WaveField {
    fn default() -> Self {
        Self {
            time: 0.0,
            paused: 0.0,
            pressure: 0.0,
            pulse_origin: Point::new(-1e5, -1e5),
            pulse_age: 10.0,
            previous_origin: Point::new(-1e5, -1e5),
            animated: false,
            flowing: false,
            drifting: false,
            settling_until: 0.0,
        }
    }
}
