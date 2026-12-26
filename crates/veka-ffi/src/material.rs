//! Veka Material System: graphic materials placed behind a view. The list of materials is closed; the
//! first one is Abstract Waves.

use std::rc::Rc;

use veka_ui::schema::{Params, Value};
use veka_ui::views::{AbstractWaves, Chroma, Material, WavesPalette};
use veka_ui::{CornerRadii, Shape, WavesTuning};

use crate::colora::{VekaPaint, take_paint};
use crate::effects::VekaBackdropShape;
use crate::{VekaElement, build_boxed, guard, take};

/// Where the three colors of Abstract Waves come from.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaWavesPalette {
    /// Drawn from the app's accent color.
    Accent,
    /// The prototype's palette (pink, purple, blue).
    Original,
    Amethyst,
    Ocean,
    Aurora,
    Sunset,
    Silver,
    /// The gradient of the Veka logo (blue, light blue, cyan), as on the website. The default.
    Veka,
}

/// When Abstract Waves shows its colors.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaWavesChroma {
    /// Always colored.
    Always,
    /// Colored when the surface holds the keyboard focus or the last press, neutral otherwise.
    Focus,
    /// Never colored.
    Monochrome,
}

/// The finer constants of Abstract Waves (the Flow studio's). The defaults are Veka's look; the values in
/// parentheses are the Flow 6.0 prototype's.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaWavesTuning {
    /// Frequency of the waves (1).
    pub frequency: f32,
    /// Bending of the waves (1).
    pub bend: f32,
    /// Height of the folds (1.45).
    pub fold_height: f32,
    /// Height of the fine fibers (0.12).
    pub fiber_height: f32,
    /// Frequency of the fibers (3.5).
    pub fiber_frequency: f32,
    /// Height of the rounded edge (4.8).
    pub bezel_height: f32,
    /// Width of the rounded edge, in points (5.8).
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
    /// How far the reflection is taken (29).
    pub reflection_offset: f32,
    /// Sharpness of the highlights (29).
    pub shininess: f32,
    /// Strength of the highlights (1).
    pub specular: f32,
    /// Strength of the rim (1).
    pub rim: f32,
    /// Shadow of the relief (0.13).
    pub shadow: f32,
    /// Strength of the spectrum's tint (1).
    pub tint: f32,
    /// Neutral veil over what is seen through (0.10).
    pub veil: f32,
    /// 0 the full matter, 1 only what is seen through, refracted (0).
    pub clarity: f32,
    /// Strength of the lens of a magnifying surface (1).
    pub lens: f32,
}

impl From<VekaWavesTuning> for WavesTuning {
    fn from(t: VekaWavesTuning) -> Self {
        WavesTuning {
            frequency: t.frequency,
            bend: t.bend,
            fold_height: t.fold_height,
            fiber_height: t.fiber_height,
            fiber_frequency: t.fiber_frequency,
            bezel_height: t.bezel_height,
            bezel_width: t.bezel_width,
            pressure: t.pressure,
            pulse: t.pulse,
            pulse_speed: t.pulse_speed,
            pulse_width: t.pulse_width,
            pulse_decay: t.pulse_decay,
            reflection: t.reflection,
            reflection_offset: t.reflection_offset,
            shininess: t.shininess,
            specular: t.specular,
            rim: t.rim,
            shadow: t.shadow,
            tint: t.tint,
            veil: t.veil,
            clarity: t.clarity,
            lens: t.lens,
            // The edge lens and the folds' light stay Veka's: a longer struct would break compiled plugins.
            ..WavesTuning::default()
        }
    }
}

impl From<WavesTuning> for VekaWavesTuning {
    fn from(t: WavesTuning) -> Self {
        VekaWavesTuning {
            frequency: t.frequency,
            bend: t.bend,
            fold_height: t.fold_height,
            fiber_height: t.fiber_height,
            fiber_frequency: t.fiber_frequency,
            bezel_height: t.bezel_height,
            bezel_width: t.bezel_width,
            pressure: t.pressure,
            pulse: t.pulse,
            pulse_speed: t.pulse_speed,
            pulse_width: t.pulse_width,
            pulse_decay: t.pulse_decay,
            reflection: t.reflection,
            reflection_offset: t.reflection_offset,
            shininess: t.shininess,
            specular: t.specular,
            rim: t.rim,
            shadow: t.shadow,
            tint: t.tint,
            veil: t.veil,
            clarity: t.clarity,
            lens: t.lens,
        }
    }
}

/// Settings of Abstract Waves, a translucent, refractive, undulating matter. Start from
/// `veka_abstract_waves_default`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaAbstractWaves {
    /// Height of the waves, from 0 to 1.
    pub amplitude: f32,
    /// Size of the waves, in points.
    pub wave_size: f32,
    /// Speed of the field: 1 normal, 0 frozen.
    pub speed: f32,
    /// Relief of this surface (1: a panel; small controls use less).
    pub intensity: f32,
    /// Displacement of the background by the relief.
    pub refraction: f32,
    /// Separation of colors by the relief.
    pub dispersion: f32,
    /// Specular highlights and rim, from 0 to 1.
    pub highlight: f32,
    /// Magnifying lens, from 0 to 1 (a slider thumb).
    pub magnification: f32,
    /// Slight blur of what is seen through, in points.
    pub blur: f32,
    /// Opacity of the matter, from 0 to 1.
    pub opacity: f32,
    pub palette: VekaWavesPalette,
    pub chroma: VekaWavesChroma,
    /// Non-zero: a press dents the field and sends a pulse through it.
    pub interactive: i32,
    pub shape: VekaBackdropShape,
    pub corner_radius: f32,
    /// The finer constants.
    pub tuning: VekaWavesTuning,
}

/// Abstract Waves with Veka's settings: amplitude 2, waves of 81 points, refraction 26.7, dispersion 8,
/// the Veka palette, always colored, interactive, corners of 16 (the Flow 6.0 prototype had amplitude 0.65,
/// refraction 26, dispersion 1.9 and the `VekaWavesTuning` values in parentheses).
#[unsafe(no_mangle)]
pub extern "C" fn veka_abstract_waves_default() -> VekaAbstractWaves {
    let w = AbstractWaves::default();
    VekaAbstractWaves {
        amplitude: w.amplitude,
        wave_size: w.wave_size,
        speed: w.speed,
        intensity: w.intensity,
        refraction: w.refraction,
        dispersion: w.dispersion,
        highlight: w.highlight,
        magnification: w.magnification,
        blur: w.blur,
        opacity: w.opacity,
        palette: VekaWavesPalette::Veka,
        chroma: VekaWavesChroma::Always,
        interactive: 1,
        shape: VekaBackdropShape::RoundedRectangle,
        corner_radius: 16.0,
        tuning: w.tuning.into(),
    }
}

fn abstract_waves(s: &VekaAbstractWaves, spectrum: Option<veka_colora::Paint>) -> Material {
    let shape = match s.shape {
        VekaBackdropShape::Rectangle => Shape::Rectangle,
        VekaBackdropShape::RoundedRectangle => Shape::RoundedRectangle(CornerRadii::all(s.corner_radius)),
        VekaBackdropShape::Capsule => Shape::Capsule,
        VekaBackdropShape::Circle => Shape::Circle,
        VekaBackdropShape::Ellipse => Shape::Ellipse,
    };
    let mut w = AbstractWaves::default()
        .amplitude(s.amplitude)
        .wave_size(s.wave_size)
        .speed(s.speed)
        .intensity(s.intensity)
        .refraction(s.refraction)
        .dispersion(s.dispersion)
        .highlight(s.highlight)
        .magnification(s.magnification)
        .blur(s.blur)
        .opacity(s.opacity)
        .shape(shape)
        .interactive(s.interactive != 0)
        .tuning(s.tuning.into())
        .chroma(match s.chroma {
            VekaWavesChroma::Always => Chroma::Always,
            VekaWavesChroma::Focus => Chroma::Focus,
            VekaWavesChroma::Monochrome => Chroma::Monochrome,
        });
    let palette = match s.palette {
        VekaWavesPalette::Accent => Some(WavesPalette::Accent),
        VekaWavesPalette::Veka => Some(WavesPalette::Veka),
        VekaWavesPalette::Original => Some(WavesPalette::Original),
        VekaWavesPalette::Amethyst => Some(WavesPalette::Amethyst),
        VekaWavesPalette::Ocean => Some(WavesPalette::Ocean),
        VekaWavesPalette::Aurora => Some(WavesPalette::Aurora),
        VekaWavesPalette::Sunset => Some(WavesPalette::Sunset),
        VekaWavesPalette::Silver => Some(WavesPalette::Silver),
    };
    if let Some(p) = palette {
        w = w.palette(p);
    }
    if let Some(p) = spectrum {
        w = w.spectrum(p);
    }
    Material::AbstractWaves(w)
}

/// Builds `name` (`material` or `materialGroup`) around `element` (consumed).
fn material_like(
    name: &str,
    element: *mut VekaElement,
    waves: *const VekaAbstractWaves,
    spectrum: *mut VekaPaint,
    smoothness: Option<f32>,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract. The element and the paint are taken back before any error.
        let child = unsafe { take(element) };
        let spectrum = (!spectrum.is_null()).then(|| unsafe { take_paint(spectrum) });
        let child = child?;
        let spectrum = spectrum.transpose()?;
        let settings = if waves.is_null() {
            veka_abstract_waves_default()
        } else {
            // SAFETY: API contract.
            unsafe { *waves }
        };
        let mut params = Params::new().with(
            "material",
            Value::Material(Rc::new(abstract_waves(&settings, spectrum))),
        );
        if let Some(s) = smoothness {
            params = params.with("smoothness", Value::Float(s as f64));
        }
        build_boxed(name, params, vec![child])
    })
}

/// Places Abstract Waves behind `element` (consumed). `waves` (NULL: the defaults) sets the matter;
/// `spectrum` (consumed, NULL: from the palette or the accent) gives its colors: a gradient (its start,
/// middle and end) or one color (with two neighbours drawn from it).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_abstract_waves(
    element: *mut VekaElement,
    waves: *const VekaAbstractWaves,
    spectrum: *mut VekaPaint,
) -> *mut VekaElement {
    material_like("material", element, waves, spectrum, None)
}

/// One surface of Abstract Waves for every `veka_abstract_waves` (and `veka_glass`) of `element`
/// (consumed): their shapes fuse like drops closer than `smoothness` points, with one continuous matter.
/// A material inside a member (a slider over a panel) stays a surface of its own, drawn over the group.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_abstract_waves_group(
    element: *mut VekaElement,
    smoothness: f32,
    waves: *const VekaAbstractWaves,
    spectrum: *mut VekaPaint,
) -> *mut VekaElement {
    material_like("materialGroup", element, waves, spectrum, Some(smoothness))
}
