//! Veka Material System: graphic materials placed behind a view. The list of materials is closed; the
//! first one is Abstract Waves. `VekaMaterial` gives every style of it with all its settings; the
//! `VekaAbstractWaves` struct came first and can't grow.

use std::ffi::c_char;
use std::rc::Rc;

use veka_ui::schema::{Params, Value};
use veka_ui::views::{AbstractWaves, Chroma, Material, WavesPalette};
use veka_ui::{CornerRadii, Shape, WavesTuning};

use crate::colora::{VekaPaint, take_paint};
use crate::effects::VekaBackdropShape;
use crate::{VekaElement, build_boxed, guard, string, take};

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
            // `VekaMaterial` sets them.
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

fn shape(shape: VekaBackdropShape, corner_radius: f32) -> Shape {
    match shape {
        VekaBackdropShape::Rectangle => Shape::Rectangle,
        VekaBackdropShape::RoundedRectangle => Shape::RoundedRectangle(CornerRadii::all(corner_radius)),
        VekaBackdropShape::Capsule => Shape::Capsule,
        VekaBackdropShape::Circle => Shape::Circle,
        VekaBackdropShape::Ellipse => Shape::Ellipse,
    }
}

impl From<VekaWavesPalette> for WavesPalette {
    fn from(p: VekaWavesPalette) -> Self {
        match p {
            VekaWavesPalette::Accent => WavesPalette::Accent,
            VekaWavesPalette::Veka => WavesPalette::Veka,
            VekaWavesPalette::Original => WavesPalette::Original,
            VekaWavesPalette::Amethyst => WavesPalette::Amethyst,
            VekaWavesPalette::Ocean => WavesPalette::Ocean,
            VekaWavesPalette::Aurora => WavesPalette::Aurora,
            VekaWavesPalette::Sunset => WavesPalette::Sunset,
            VekaWavesPalette::Silver => WavesPalette::Silver,
        }
    }
}

impl From<VekaWavesChroma> for Chroma {
    fn from(c: VekaWavesChroma) -> Self {
        match c {
            VekaWavesChroma::Always => Chroma::Always,
            VekaWavesChroma::Focus => Chroma::Focus,
            VekaWavesChroma::Monochrome => Chroma::Monochrome,
        }
    }
}

fn abstract_waves(s: &VekaAbstractWaves, spectrum: Option<veka_colora::Paint>) -> Material {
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
        .shape(shape(s.shape, s.corner_radius))
        .interactive(s.interactive != 0)
        .tuning(s.tuning.into())
        .chroma(s.chroma.into())
        .palette(s.palette.into());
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

/// One surface of Abstract Waves for every `veka_abstract_waves` (and `veka_backdrop_effect`) of `element`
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

/// The styles of a material. From `UltraThin` to `UltraThick`: the blurred material of the menus, as
/// SwiftUI's, more and more opaque.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaMaterialStyle {
    /// The translucent, refractive, undulating matter of `veka_abstract_waves`.
    AbstractWaves,
    /// The still, neutral matter of sidebars, cards and toolbar capsules.
    Panel,
    /// The clearest, for a few words over a picture.
    UltraThin,
    /// Mostly clear.
    Thin,
    /// The one to start with.
    Regular,
    /// Mostly opaque.
    Thick,
    /// The most opaque, for longer text.
    UltraThick,
}

/// The numbers of a material, for `veka_material_set`. Each style starts from its own values.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaMaterialSetting {
    /// Height of the waves.
    Amplitude,
    /// Size of the waves, in points.
    WaveSize,
    /// Speed of the field: 1 normal, 0 frozen.
    Speed,
    /// Relief of this surface (1: a panel; small controls use less).
    Intensity,
    /// Displacement of the background by the relief.
    Refraction,
    /// Separation of colors by the relief.
    Dispersion,
    /// Specular highlights and rim, from 0 to 1.
    Highlight,
    /// Magnifying lens, from 0 to 1 (a slider thumb).
    Magnification,
    /// Blur of what is seen through, in points.
    Blur,
    /// Opacity of the matter, from 0 to 1.
    Opacity,
    /// Frequency of the waves.
    Frequency,
    /// Bending of the waves.
    Bend,
    /// Height of the folds.
    FoldHeight,
    /// Height of the fine fibers.
    FiberHeight,
    /// Frequency of the fibers.
    FiberFrequency,
    /// Height of the rounded edge.
    BezelHeight,
    /// Width of the rounded edge, in points.
    BezelWidth,
    /// Depth of the dent under a press.
    Pressure,
    /// Strength of the pulse ring.
    Pulse,
    /// Speed of the ring, in points per second.
    PulseSpeed,
    /// Width of the ring, in points.
    PulseWidth,
    /// Decay of the ring, per second.
    PulseDecay,
    /// Strength of the reflection.
    Reflection,
    /// How far the reflection is taken.
    ReflectionOffset,
    /// Sharpness of the highlights.
    Shininess,
    /// Strength of the highlights.
    Specular,
    /// Strength of the rim.
    Rim,
    /// Shadow of the relief.
    Shadow,
    /// Strength of the spectrum's tint.
    Tint,
    /// Neutral veil over what is seen through, from 0 to 1.
    Veil,
    /// 0 the full matter, 1 only what is seen through, refracted.
    Clarity,
    /// Strength of the lens of a magnifying surface.
    Lens,
    /// How far the edge bends what is beside it, in points.
    EdgeRefraction,
    /// Width of that lens, in points.
    EdgeWidth,
    /// How much the folds are seen by themselves.
    FoldLight,
    /// The light on the edge (0: none).
    EdgeLight,
}

/// Experimental: how the shape of a view in a `veka_material_group` enters and leaves it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaMaterialTransition {
    /// It grows out of a neighbour closer than the group's smoothness, and goes back into it. The default.
    MatchedGeometry,
    /// It condenses in place.
    Materialize,
    /// No motion of its own.
    Identity,
}

/// A material and its settings (`veka_material_new`). Opaque. Like a paint, it is consumed by the function
/// that lays it, even on an error.
pub struct VekaMaterial {
    pub(crate) waves: AbstractWaves,
}

/// A material of this `style`, with Veka's settings. Give it to `veka_material` or `veka_material_group`.
#[unsafe(no_mangle)]
pub extern "C" fn veka_material_new(style: VekaMaterialStyle) -> *mut VekaMaterial {
    let waves = match style {
        VekaMaterialStyle::AbstractWaves => Material::abstract_waves(),
        VekaMaterialStyle::Panel => Material::panel(),
        VekaMaterialStyle::UltraThin => Material::ultra_thin(),
        VekaMaterialStyle::Thin => Material::thin(),
        VekaMaterialStyle::Regular => Material::regular(),
        VekaMaterialStyle::Thick => Material::thick(),
        VekaMaterialStyle::UltraThick => Material::ultra_thick(),
    };
    Box::into_raw(Box::new(VekaMaterial { waves }))
}

/// A copy of a material, to lay the same one on several views. `material` stays yours.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_material_copy(material: *const VekaMaterial) -> *mut VekaMaterial {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let waves = unsafe { material.as_ref() }.ok_or(NULL_MATERIAL)?.waves.clone();
        Ok(Box::into_raw(Box::new(VekaMaterial { waves })))
    })
}

/// Frees a material given to no function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_material_free(material: *mut VekaMaterial) {
    if !material.is_null() {
        // SAFETY: API contract.
        drop(unsafe { Box::from_raw(material) });
    }
}

const NULL_MATERIAL: &str = "material: NULL";

/// Changes `material` with `change`: 0, or -1 when it is NULL.
unsafe fn edit(material: *mut VekaMaterial, change: impl FnOnce(&mut AbstractWaves)) -> i32 {
    guard(-1, || {
        // SAFETY: API contract.
        change(&mut unsafe { material.as_mut() }.ok_or(NULL_MATERIAL)?.waves);
        Ok(0)
    })
}

/// Sets one number of `material`. Returns 0, or -1 on an error (`veka_last_error`), as every
/// `veka_material_set…`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_material_set(
    material: *mut VekaMaterial,
    setting: VekaMaterialSetting,
    value: f32,
) -> i32 {
    use VekaMaterialSetting as S;
    let field = |w: &mut AbstractWaves| {
        *match setting {
            S::Amplitude => &mut w.amplitude,
            S::WaveSize => &mut w.wave_size,
            S::Speed => &mut w.speed,
            S::Intensity => &mut w.intensity,
            S::Refraction => &mut w.refraction,
            S::Dispersion => &mut w.dispersion,
            S::Highlight => &mut w.highlight,
            S::Magnification => &mut w.magnification,
            S::Blur => &mut w.blur,
            S::Opacity => &mut w.opacity,
            S::Frequency => &mut w.tuning.frequency,
            S::Bend => &mut w.tuning.bend,
            S::FoldHeight => &mut w.tuning.fold_height,
            S::FiberHeight => &mut w.tuning.fiber_height,
            S::FiberFrequency => &mut w.tuning.fiber_frequency,
            S::BezelHeight => &mut w.tuning.bezel_height,
            S::BezelWidth => &mut w.tuning.bezel_width,
            S::Pressure => &mut w.tuning.pressure,
            S::Pulse => &mut w.tuning.pulse,
            S::PulseSpeed => &mut w.tuning.pulse_speed,
            S::PulseWidth => &mut w.tuning.pulse_width,
            S::PulseDecay => &mut w.tuning.pulse_decay,
            S::Reflection => &mut w.tuning.reflection,
            S::ReflectionOffset => &mut w.tuning.reflection_offset,
            S::Shininess => &mut w.tuning.shininess,
            S::Specular => &mut w.tuning.specular,
            S::Rim => &mut w.tuning.rim,
            S::Shadow => &mut w.tuning.shadow,
            S::Tint => &mut w.tuning.tint,
            S::Veil => &mut w.tuning.veil,
            S::Clarity => &mut w.tuning.clarity,
            S::Lens => &mut w.tuning.lens,
            S::EdgeRefraction => &mut w.tuning.edge_refraction,
            S::EdgeWidth => &mut w.tuning.edge_width,
            S::FoldLight => &mut w.tuning.fold_light,
            S::EdgeLight => &mut w.tuning.edge_light,
        } = value
    };
    // SAFETY: API contract.
    unsafe { edit(material, field) }
}

/// The shape of the surface (a rounded rectangle of 16 points otherwise). `corner_radius` only serves
/// `RoundedRectangle`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_material_set_shape(
    material: *mut VekaMaterial,
    shape: VekaBackdropShape,
    corner_radius: f32,
) -> i32 {
    // SAFETY: API contract.
    unsafe { edit(material, |w| w.shape = Some(self::shape(shape, corner_radius))) }
}

/// The colors, from a palette. Without one: Veka's, or those of the app's tint where it set one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_material_set_palette(
    material: *mut VekaMaterial,
    palette: VekaWavesPalette,
) -> i32 {
    // SAFETY: API contract.
    unsafe { edit(material, |w| w.palette = Some(palette.into())) }
}

/// The colors, from a paint (consumed): a gradient (its start, middle and end) or one color (with two
/// neighbours drawn from it). Wins over the palette.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_material_set_spectrum(
    material: *mut VekaMaterial,
    spectrum: *mut VekaPaint,
) -> i32 {
    guard(-1, || {
        // SAFETY: API contract. The paint is taken back before any error.
        let spectrum = unsafe { take_paint(spectrum) }?;
        // SAFETY: API contract.
        unsafe { material.as_mut() }.ok_or(NULL_MATERIAL)?.waves.spectrum = Some(spectrum);
        Ok(0)
    })
}

/// When the surface shows its colors. Every style but `AbstractWaves` starts neutral (`Monochrome`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_material_set_chroma(
    material: *mut VekaMaterial,
    chroma: VekaWavesChroma,
) -> i32 {
    // SAFETY: API contract.
    unsafe { edit(material, |w| w.chroma = chroma.into()) }
}

/// Whether a press dents the surface and sends a pulse through it (true).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_material_set_interactive(
    material: *mut VekaMaterial,
    interactive: bool,
) -> i32 {
    // SAFETY: API contract.
    unsafe { edit(material, |w| w.interactive = interactive) }
}

/// Experimental: pressed, the surface swells and stretches toward the pointer (false).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_material_set_elastic(material: *mut VekaMaterial, elastic: bool) -> i32 {
    // SAFETY: API contract.
    unsafe { edit(material, |w| w.elastic = elastic) }
}

/// Builds `name` around `element` with `material` (both consumed).
unsafe fn lay(
    name: &str,
    element: *mut VekaElement,
    material: *mut VekaMaterial,
    smoothness: Option<f32>,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract. Both are taken back before any error.
        let child = unsafe { take(element) };
        let material = (!material.is_null()).then(|| unsafe { Box::from_raw(material) });
        let child = child?;
        let waves = material.ok_or(NULL_MATERIAL)?.waves;
        let mut params = Params::new().with("material", Value::Material(Rc::new(waves.into())));
        if let Some(s) = smoothness {
            params = params.with("smoothness", Value::Float(s as f64));
        }
        build_boxed(name, params, vec![child])
    })
}

/// Lays `material` behind `element` (both consumed):
/// `veka_material(view, veka_material_new(VEKA_MATERIAL_STYLE_REGULAR))`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_material(
    element: *mut VekaElement,
    material: *mut VekaMaterial,
) -> *mut VekaElement {
    // SAFETY: API contract.
    unsafe { lay("material", element, material, None) }
}

/// One surface of `material` for every material and `veka_backdrop_effect` of `element` (both consumed): their shapes fuse
/// like drops closer than `smoothness` points.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_material_group(
    element: *mut VekaElement,
    smoothness: f32,
    material: *mut VekaMaterial,
) -> *mut VekaElement {
    // SAFETY: API contract.
    unsafe { lay("materialGroup", element, material, Some(smoothness)) }
}

/// Builds `name` around `element` (consumed) with an identifier.
unsafe fn identified(name: &str, element: *mut VekaElement, id: *const c_char) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract. The element is taken back before any error.
        let child = unsafe { take(element) };
        let id = unsafe { string(id, "id") }?;
        build_boxed(
            name,
            Params::new().with("id", Value::String(id.into())),
            vec![child?],
        )
    })
}

/// Experimental: in a `veka_material_group`, the views with the same `id` make one shape, even apart. After
/// `veka_material`. Takes `element` and gives it back.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_material_union(
    element: *mut VekaElement,
    id: *const c_char,
) -> *mut VekaElement {
    // SAFETY: API contract.
    unsafe { identified("materialUnion", element, id) }
}

/// Experimental: names the shape of a view in a `veka_material_group`. When it appears or disappears during
/// an animation, its shape grows out of its neighbour and goes back into it. After `veka_material`. Takes
/// `element` and gives it back.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_material_id(element: *mut VekaElement, id: *const c_char) -> *mut VekaElement {
    // SAFETY: API contract.
    unsafe { identified("materialID", element, id) }
}

/// Experimental: how the shape of a view in a `veka_material_group` enters and leaves it. After
/// `veka_material`. Takes `element` and gives it back.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_material_transition(
    element: *mut VekaElement,
    transition: VekaMaterialTransition,
) -> *mut VekaElement {
    let name = match transition {
        VekaMaterialTransition::MatchedGeometry => "matchedGeometry",
        VekaMaterialTransition::Materialize => "materialize",
        VekaMaterialTransition::Identity => "identity",
    };
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let child = unsafe { take(element) }?;
        build_boxed(
            "materialTransition",
            Params::new().with("transition", Value::Enum(name.into())),
            vec![child],
        )
    })
}
