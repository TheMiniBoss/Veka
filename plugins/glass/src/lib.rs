//! The `veka/glass` plugin: every glass of Veka in one place, drawn with `veka_backdrop_effect`.
//!
//! ```text
//! glass.Glass(cornerRadius: 28, interactive: true) { Text("Liquid glass").padding(20) }
//! glass.GlassGroup(smoothness: 14) {
//!     HStack { glass.Glass { Text("Home") }  glass.Glass { Text("Search") } }
//! }
//! glass.FrostedGlass(radius: 30) { Text("Frosted").padding(20) }
//! ```

pub mod look;

use std::ffi::CString;
use std::mem::offset_of;

use veka_plugin::veka::{
    VekaApi, VekaBackdropShader, VekaBackdropShape, VekaElement, VekaHierarchy, VekaPaint, VekaShader,
    VekaShaderArg, VekaShaderArgKind,
};
use veka_plugin::{Element, Plugin, Value, ViewCall, veka};

use crate::look::{Glass, Optics, SOURCE};

fn init(plugin: &mut Plugin) -> Result<(), String> {
    if !plugin.can_build_views() || !veka().has(offset_of!(VekaApi, backdrop_effect_group)) {
        return Err("glass needs Veka 0.131 or later".into());
    }
    plugin
        .view("Glass", |call| glass(call, None))?
        .view("GlassGroup", |call| {
            let smoothness = number(call, "smoothness")?.unwrap_or(16.0);
            glass(call, Some(smoothness))
        })?
        .view("FrostedGlass", frosted)?;
    Ok(())
}

veka_plugin::veka_plugin!(init);

// --- Arguments --------------------------------------------------------------------------------------------

fn number(call: &ViewCall, name: &str) -> Result<Option<f32>, String> {
    match call.arg(name) {
        None | Some(Value::Nothing) => Ok(None),
        Some(v) => match v.as_number() {
            Some(n) => Ok(Some(n as f32)),
            None => Err(format!("`{name}`: a number is expected")),
        },
    }
}

/// The number `name` into `value`, when it is given.
fn set(call: &ViewCall, name: &str, value: &mut f32) -> Result<(), String> {
    *value = number(call, name)?.unwrap_or(*value);
    Ok(())
}

fn text<'a>(call: &'a ViewCall, name: &str) -> Result<Option<&'a str>, String> {
    match call.arg(name) {
        None | Some(Value::Nothing) => Ok(None),
        Some(Value::Text(t)) => Ok(Some(t)),
        Some(_) => Err(format!("`{name}`: a text is expected")),
    }
}

fn shape(call: &ViewCall, default: (VekaBackdropShape, f32)) -> Result<(VekaBackdropShape, f32), String> {
    let corner = number(call, "cornerRadius")?;
    Ok(match text(call, "shape")? {
        None => corner.map_or(default, |r| (VekaBackdropShape::RoundedRectangle, r)),
        Some("rectangle") => (VekaBackdropShape::Rectangle, 0.0),
        Some("roundedRectangle") => (VekaBackdropShape::RoundedRectangle, corner.unwrap_or(16.0)),
        Some("capsule") => (VekaBackdropShape::Capsule, 0.0),
        Some("circle") => (VekaBackdropShape::Circle, 0.0),
        Some("ellipse") => (VekaBackdropShape::Ellipse, 0.0),
        Some(other) => {
            return Err(format!(
                "`shape`: `{other}` is not rectangle, roundedRectangle, capsule, circle or ellipse"
            ));
        }
    })
}

/// The color of `#RRGGBB`.
fn hex(name: &str) -> Option<u32> {
    let digits = name.strip_prefix('#')?;
    (digits.len() == 6)
        .then(|| u32::from_str_radix(digits, 16).ok())
        .flatten()
}

/// `tint: "Pink"` (a token) or `tint: "#FF2D55"`; null without one.
fn tint(call: &ViewCall) -> Result<*mut VekaPaint, String> {
    let Some(name) = text(call, "tint")?.filter(|n| !n.is_empty()) else {
        return Ok(std::ptr::null_mut());
    };
    let v = veka();
    if name.starts_with('#') {
        let rgb = hex(name).ok_or_else(|| format!("`tint`: `{name}` is not a color such as \"#FF2D55\""))?;
        // SAFETY: functions of the table, with plain values.
        return Ok(unsafe { (v.solid)((v.hex)(rgb)) });
    }
    let token = CString::new(name).map_err(|_| "`tint`: a token or \"#RRGGBB\" is expected".to_string())?;
    // SAFETY: the string lives through the call.
    Ok(unsafe { (v.token)(token.as_ptr(), VekaHierarchy::Primary) })
}

fn content(call: &mut ViewCall) -> Element {
    let mut items = call.take_children();
    match items.len() {
        1 => items.remove(0),
        _ => Element::vstack(0.0, items),
    }
}

// --- Views ------------------------------------------------------------------------------------------------

/// `glass.Glass` or, with a `smoothness`, `glass.GlassGroup`.
fn glass(call: &mut ViewCall, group: Option<f32>) -> Result<Element, String> {
    let mut g = match text(call, "style")? {
        None | Some("regular") => Glass::REGULAR,
        Some("clear") => Glass::CLEAR,
        Some(other) => return Err(format!("`style`: `{other}` is not regular or clear")),
    };
    set(call, "clarity", &mut g.clarity)?;
    set(call, "refraction", &mut g.refraction)?;
    set(call, "bezel", &mut g.bezel)?;
    set(call, "aberration", &mut g.aberration)?;
    set(call, "highlight", &mut g.highlight)?;
    set(call, "shadow", &mut g.shadow)?;
    let interactive = matches!(call.arg("interactive"), Some(Value::Bool(true)));
    let (shape, corner) = shape(call, (VekaBackdropShape::Capsule, 0.0))?;
    let tint = tint(call)?;
    let optics = g.optics(!tint.is_null());
    content(call).map(|el| draw(el, &optics, interactive, (shape, corner), tint, group))
}

fn draw(
    el: *mut VekaElement,
    optics: &Optics,
    interactive: bool,
    (shape, corner_radius): (VekaBackdropShape, f32),
    tint: *mut VekaPaint,
    group: Option<f32>,
) -> *mut VekaElement {
    let source = CString::new(SOURCE).unwrap_or_default();
    let args = optics.args.map(|[x, y]| VekaShaderArg {
        kind: VekaShaderArgKind::Float2,
        value: [x, y, 0.0, 0.0],
    });
    let effect = VekaBackdropShader {
        shader: VekaShader {
            source: source.as_ptr(),
            function: std::ptr::null(),
            args: args.as_ptr(),
            arg_count: args.len(),
        },
        blur: optics.blur,
        reach: optics.reach,
        margin: optics.margin,
        tint_amount: optics.tint_amount,
        interactive: i32::from(interactive),
        shape,
        corner_radius,
    };
    let v = veka();
    // SAFETY: the element and the tint are given to Veka; the rest lives through the call.
    unsafe {
        match group {
            Some(smoothness) => (v.backdrop_effect_group)(el, smoothness, &effect, tint),
            None => (v.backdrop_effect)(el, &effect, tint),
        }
    }
}

/// `glass.FrostedGlass`: a strong blur, a tint of the window background, a little grain.
fn frosted(call: &mut ViewCall) -> Result<Element, String> {
    // SAFETY: a function of the table without arguments.
    let mut b = unsafe { (veka().backdrop_default)() };
    (b.radius, b.tint_amount, b.saturation, b.noise) = (30.0, 0.35, 1.6, 0.035);
    set(call, "radius", &mut b.radius)?;
    set(call, "tintAmount", &mut b.tint_amount)?;
    set(call, "saturation", &mut b.saturation)?;
    set(call, "noise", &mut b.noise)?;
    (b.shape, b.corner_radius) = shape(call, (VekaBackdropShape::RoundedRectangle, 16.0))?;
    let tint = tint(call)?;
    // SAFETY: the element and the tint are given to Veka; the settings live through the call.
    content(call).map(|el| unsafe { (veka().backdrop)(el, &b, tint) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clear_glass_shows_more() {
        let (regular, clear) = (Glass::REGULAR.optics(false), Glass::CLEAR.optics(false));
        assert!(clear.blur < regular.blur && clear.tint_amount < regular.tint_amount);
        assert!(Glass::REGULAR.optics(true).tint_amount > regular.tint_amount);
    }

    #[test]
    fn colors_are_read() {
        assert_eq!(hex("#FF2D55"), Some(0xFF2D55));
        assert_eq!(hex("#F25"), None);
        assert_eq!(hex("Pink"), None);
    }
}
