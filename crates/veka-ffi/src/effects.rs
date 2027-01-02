//! Effects that read the backdrop: its blur, and the shaders of the app over it.

use veka_ui::schema::{Params, Value};
use veka_ui::views::BackdropShader;
use veka_ui::{CornerRadii, Shape};

use crate::app::VekaApp;
use crate::colora::{VekaPaint, take_paint};
use crate::shader::{VekaShader, shader_of};
use crate::{VekaElement, boxed, build_boxed, guard, take};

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

/// Settings of a backdrop blur. Start from `veka_backdrop_default`.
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

/// A surface that a WGSL function of the app draws from what is behind an element: glass, water. Start from
/// `veka_backdrop_shader_default`. Lengths are in points.
///
/// The function is `fn effect(position: vec2f, ...) -> vec4f`, followed by the arguments of `shader`: the pixel,
/// premultiplied, in linear light. It may call `behind(position, blur) -> vec4f`,
/// `shape_distance(position) -> f32` (negative inside), `pointer() -> vec3f` (z: 1 when it is there),
/// `tint() -> vec4f` (a: its share), `view_size()`, `pixel()` and `reduced()`.
#[repr(C)]
pub struct VekaBackdropShader {
    pub shader: VekaShader,
    /// The strongest blur the function asks of `behind`.
    pub blur: f32,
    /// How far from a pixel the function reads what is behind.
    pub reach: f32,
    /// How far around the shape the function draws (a shadow).
    pub margin: f32,
    /// Share of the tint, from 0 to 1.
    pub tint_amount: f32,
    /// Not zero: drawn again when the pointer moves.
    pub interactive: i32,
    pub shape: VekaBackdropShape,
    pub corner_radius: f32,
}

/// A backdrop shader without its source: no blur, a reach of 32, a rectangle, 15% of tint.
#[unsafe(no_mangle)]
pub extern "C" fn veka_backdrop_shader_default() -> VekaBackdropShader {
    VekaBackdropShader {
        shader: VekaShader {
            source: std::ptr::null(),
            function: std::ptr::null(),
            args: std::ptr::null(),
            arg_count: 0,
        },
        blur: 0.0,
        reach: 32.0,
        margin: 0.0,
        tint_amount: 0.15,
        interactive: 0,
        shape: VekaBackdropShape::Rectangle,
        corner_radius: 0.0,
    }
}

/// # Safety
/// `effect` is NULL or valid as `VekaBackdropShader`; `tint` is NULL or a paint of this API, consumed.
unsafe fn backdrop_shader(
    effect: *const VekaBackdropShader,
    tint: *mut VekaPaint,
    what: &str,
) -> Result<BackdropShader, String> {
    // SAFETY: contract of the API. The paint is taken back before any error.
    let tint = (!tint.is_null()).then(|| unsafe { take_paint(tint) });
    // SAFETY: contract of the API.
    let e = unsafe { effect.as_ref() }.ok_or_else(|| format!("{what}: NULL effect"))?;
    // SAFETY: contract of the API.
    let mut out = BackdropShader::new(unsafe { shader_of(&e.shader, what) }?)
        .blur(e.blur)
        .reach(e.reach)
        .margin(e.margin)
        .interactive(e.interactive != 0)
        .shape(match e.shape {
            VekaBackdropShape::Rectangle => Shape::Rectangle,
            VekaBackdropShape::RoundedRectangle => Shape::RoundedRectangle(CornerRadii::all(e.corner_radius)),
            VekaBackdropShape::Capsule => Shape::Capsule,
            VekaBackdropShape::Circle => Shape::Circle,
            VekaBackdropShape::Ellipse => Shape::Ellipse,
        });
    out.tint_amount = e.tint_amount;
    if let Some(t) = tint {
        out.tint = t?;
    }
    Ok(out)
}

/// Draws a surface behind `element` (consumed) with a WGSL function that reads what is there. `tint` (consumed)
/// may be NULL: the window background. In a `veka_backdrop_effect_group`, the element only gives its shape to
/// the group. Without transparency, the shape is filled with the tint.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_backdrop_effect(
    element: *mut VekaElement,
    effect: *const VekaBackdropShader,
    tint: *mut VekaPaint,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API. Element and paint taken back before any error.
        let (child, effect) = unsafe {
            (
                take(element),
                backdrop_shader(effect, tint, "veka_backdrop_effect"),
            )
        };
        Ok(boxed(child?.backdrop_effect(effect?)))
    })
}

/// A single surface for all the `veka_backdrop_effect` of `element` (consumed): their shapes merge like drops
/// within `smoothness` points. `effect` and `tint` (consumed, may be NULL) draw it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_backdrop_effect_group(
    element: *mut VekaElement,
    smoothness: f32,
    effect: *const VekaBackdropShader,
    tint: *mut VekaPaint,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API. Element and paint taken back before any error.
        let (child, effect) = unsafe {
            (
                take(element),
                backdrop_shader(effect, tint, "veka_backdrop_effect_group"),
            )
        };
        Ok(boxed(child?.backdrop_effect_group(smoothness, effect?)))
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
