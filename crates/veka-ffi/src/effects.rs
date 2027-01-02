//! Effects that read the backdrop: blur and frosted glass.

use veka_ui::schema::{Params, Value};

use crate::app::VekaApp;
use crate::colora::{VekaPaint, take_paint};
use crate::{VekaElement, build_boxed, guard, take};

/// Shape cut out by an effect.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaBackdropShape {
    Rectangle,
    /// Corners rounded by `corner_radius`.
    RoundedRectangle,
    Capsule,
    Circle,
    Ellipse,
}

/// Settings of a backdrop blur. Start from `veka_backdrop_default` or `veka_frosted_glass_default`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaBackdrop {
    /// Radius of the blur, in points.
    pub radius: f32,
    pub shape: VekaBackdropShape,
    pub corner_radius: f32,
    /// Share of the tint, from 0 to 1.
    pub tint_amount: f32,
    /// 1 = unchanged.
    pub saturation: f32,
    /// Grain, from 0 to 1.
    pub noise: f32,
}

/// Backdrop blur: radius 20, rectangle, tint of the window background at 15%, saturation 1.4.
#[unsafe(no_mangle)]
pub extern "C" fn veka_backdrop_default() -> VekaBackdrop {
    VekaBackdrop {
        radius: 20.0,
        shape: VekaBackdropShape::Rectangle,
        corner_radius: 0.0,
        tint_amount: 0.15,
        saturation: 1.4,
        noise: 0.0,
    }
}

/// Frosted glass: radius 30, corners of 16, tint at 35%, saturation 1.6, a little grain.
#[unsafe(no_mangle)]
pub extern "C" fn veka_frosted_glass_default() -> VekaBackdrop {
    VekaBackdrop {
        radius: 30.0,
        shape: VekaBackdropShape::RoundedRectangle,
        corner_radius: 16.0,
        tint_amount: 0.35,
        saturation: 1.6,
        noise: 0.035,
    }
}

fn shape_name(shape: VekaBackdropShape) -> &'static str {
    match shape {
        VekaBackdropShape::Rectangle => "rectangle",
        VekaBackdropShape::RoundedRectangle => "roundedRectangle",
        VekaBackdropShape::Capsule => "capsule",
        VekaBackdropShape::Circle => "circle",
        VekaBackdropShape::Ellipse => "ellipse",
    }
}

fn num(v: f32) -> Value {
    Value::Float(v as f64)
}

fn backdrop_params(b: &VekaBackdrop) -> Params {
    Params::new()
        .with("radius", num(b.radius))
        .with("shape", Value::Enum(shape_name(b.shape).into()))
        .with("cornerRadius", num(b.corner_radius))
        .with("tintAmount", num(b.tint_amount))
        .with("saturation", num(b.saturation))
        .with("noise", num(b.noise))
}

/// Blurs what is drawn behind `element` (consumed). `tint` (consumed) may be NULL: tint of the window
/// background.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_backdrop(
    element: *mut VekaElement,
    blur: *const VekaBackdrop,
    tint: *mut VekaPaint,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API. Element and paint taken back before any error.
        let child = unsafe { take(element) };
        let tint = (!tint.is_null()).then(|| unsafe { take_paint(tint) });
        let child = child?;
        if blur.is_null() {
            return Err("veka_backdrop: NULL settings".into());
        }
        // SAFETY: contract of the API.
        let mut params = backdrop_params(unsafe { &*blur });
        if let Some(t) = tint {
            params = params.with("tint", Value::Paint(t?));
        }
        build_boxed("backdropBlur", params, vec![child])
    })
}

/// Backdrop blur of radius `radius` (rectangle, default settings).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_backdrop_blur(element: *mut VekaElement, radius: f32) -> *mut VekaElement {
    let b = VekaBackdrop {
        radius,
        ..veka_backdrop_default()
    };
    // SAFETY: contract of the API.
    unsafe { veka_backdrop(element, &b, std::ptr::null_mut()) }
}

/// Frosted glass with its default settings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_frosted_glass(element: *mut VekaElement) -> *mut VekaElement {
    let b = veka_frosted_glass_default();
    // SAFETY: contract of the API.
    unsafe { veka_backdrop(element, &b, std::ptr::null_mut()) }
}

/// Settings of a liquid glass (as Liquid Glass 27). Start from `veka_glass_regular` or `veka_glass_clear`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaGlass {
    /// From 0 (tinted) to 1 (clear).
    pub clarity: f32,
    /// Not zero: the highlight follows the pointer.
    pub interactive: i32,
    pub shape: VekaBackdropShape,
    pub corner_radius: f32,
    /// Displacement of the background at the edge, in points.
    pub refraction: f32,
    /// Width of the curved edge, in points.
    pub bezel: f32,
    /// Separation of colors at the edge, from 0 to 1.
    pub aberration: f32,
    /// Highlight of the edge, from 0 to 1.
    pub highlight: f32,
    /// Drop shadow, from 0 to 1.
    pub shadow: f32,
}

/// The "Default" setting: clarity 0.4, capsule, refraction 22, edge 18.
#[unsafe(no_mangle)]
pub extern "C" fn veka_glass_regular() -> VekaGlass {
    let g = veka_ui::views::Glass::regular();
    VekaGlass {
        clarity: g.clarity,
        interactive: 0,
        shape: VekaBackdropShape::Capsule,
        corner_radius: 0.0,
        refraction: g.refraction,
        bezel: g.bezel,
        aberration: g.aberration,
        highlight: g.highlight,
        shadow: g.shadow,
    }
}

/// The "Clear" setting: as `veka_glass_regular`, clarity 0.9.
#[unsafe(no_mangle)]
pub extern "C" fn veka_glass_clear() -> VekaGlass {
    VekaGlass {
        clarity: veka_ui::views::Glass::clear().clarity,
        ..veka_glass_regular()
    }
}

fn glass_params(g: &VekaGlass) -> Params {
    Params::new()
        .with("clarity", num(g.clarity))
        .with("interactive", Value::Bool(g.interactive != 0))
        .with("shape", Value::Enum(shape_name(g.shape).into()))
        .with("cornerRadius", num(g.corner_radius))
        .with("refraction", num(g.refraction))
        .with("bezel", num(g.bezel))
        .with("aberration", num(g.aberration))
        .with("highlight", num(g.highlight))
        .with("shadow", num(g.shadow))
}

/// Builds `name` (glass or group) around `element` (consumed), with `tint` (consumed, NULL: tint of the
/// window background).
fn glass_like(
    name: &str,
    element: *mut VekaElement,
    glass: *const VekaGlass,
    tint: *mut VekaPaint,
    extra: Option<(&str, f32)>,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API. Element and paint taken back before any error.
        let child = unsafe { take(element) };
        let tint = (!tint.is_null()).then(|| unsafe { take_paint(tint) });
        let child = child?;
        let mut params = if glass.is_null() {
            Params::new()
        } else {
            // SAFETY: contract of the API.
            glass_params(unsafe { &*glass })
        };
        if let Some(t) = tint {
            params = params.with("tint", Value::Paint(t?));
        }
        if let Some((k, v)) = extra {
            params = params.with(k, num(v));
        }
        build_boxed(name, params, vec![child])
    })
}

/// Puts a liquid glass under `element` (consumed). `glass` NULL: `veka_glass_regular`. `tint` (consumed) may
/// be NULL. In a `veka_glass_group`, the element only gives its shape to the group.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_glass(
    element: *mut VekaElement,
    glass: *const VekaGlass,
    tint: *mut VekaPaint,
) -> *mut VekaElement {
    glass_like("glass", element, glass, tint, None)
}

/// A single glass for all the `veka_glass` of `element` (consumed): their shapes merge like drops within
/// `smoothness` points. `glass` (NULL: by default) and `tint` set this glass.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_glass_group(
    element: *mut VekaElement,
    smoothness: f32,
    glass: *const VekaGlass,
    tint: *mut VekaPaint,
) -> *mut VekaElement {
    glass_like(
        "glassGroup",
        element,
        glass,
        tint,
        Some(("smoothness", smoothness)),
    )
}

/// The background ripples in the shape of `element` (consumed): `strength` points of displacement, waves of
/// `scale` points, `speed` 1 = normal, 0 = frozen.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_liquid_distortion(
    element: *mut VekaElement,
    strength: f32,
    scale: f32,
    speed: f32,
    shape: VekaBackdropShape,
    corner_radius: f32,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let child = unsafe { take(element) }?;
        let params = Params::new()
            .with("strength", num(strength))
            .with("scale", num(scale))
            .with("speed", num(speed))
            .with("shape", Value::Enum(shape_name(shape).into()))
            .with("cornerRadius", num(corner_radius));
        build_boxed("liquidDistortion", params, vec![child])
    })
}

/// Quality of the backdrop effects.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaBackdropQuality {
    /// No effect: a plain tint instead.
    Off,
    /// A single level of blur, without grain.
    Low,
    High,
}

/// Sets the quality of the backdrop effects of all windows (by default: `HIGH`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_app_set_backdrop_quality(
    app: *mut VekaApp,
    quality: VekaBackdropQuality,
) -> i32 {
    guard(-1, || {
        if app.is_null() {
            return Err("application NULL".into());
        }
        // SAFETY: contract of the API.
        let app = unsafe { &mut *app };
        let q = match quality {
            VekaBackdropQuality::Off => veka_ui::BackdropQuality::Off,
            VekaBackdropQuality::Low => veka_ui::BackdropQuality::Low,
            VekaBackdropQuality::High => veka_ui::BackdropQuality::High,
        };
        app.app = std::mem::take(&mut app.app).backdrop_quality(q);
        Ok(0)
    })
}

/// How a view blends with what is drawn behind it (same names as in SwiftUI).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaBlendMode {
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    SoftLight,
    HardLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
    /// The group only draws where the background is drawn already.
    SourceAtop,
    /// The group goes behind what is drawn already.
    DestinationOver,
    /// The group erases the background (cuts a hole of its shape).
    DestinationOut,
    PlusDarker,
    PlusLighter,
    /// What is drawn already only stays where the group is opaque (a mask).
    DestinationIn,
}

/// Blends `element` with what is drawn behind it, as a whole (the subtree is first drawn apart). Takes
/// `element` back.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_blend_mode(element: *mut VekaElement, mode: VekaBlendMode) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let child = unsafe { take(element) }?;
        let name = veka_ui::BlendMode::NAMES[mode as usize];
        build_boxed(
            "blendMode",
            Params::new().with_static("mode", Value::Enum(name.into())),
            vec![child],
        )
    })
}

/// Draws `element` apart before compositing it: an opacity applied afterwards makes it transparent as a
/// whole. Takes `element` back.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_compositing_group(element: *mut VekaElement) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let child = unsafe { take(element) }?;
        build_boxed("compositingGroup", Params::new(), vec![child])
    })
}
