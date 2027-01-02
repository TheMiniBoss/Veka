//! Shaders on a view in C (`veka_color_effect`, `veka_distortion_effect`, `veka_layer_effect`): a WGSL
//! function drawn by Veka's renderer.

use std::ffi::c_char;

use veka_ui::{Color, MAX_SHADER_ARGS, Shader, Size};

use crate::{VekaElement, boxed, guard, string, take};

/// The type of a shader argument.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaShaderArgKind {
    /// `f32`: `value[0]`.
    Float = 0,
    /// `vec2f`: `value[0]` and `value[1]`.
    Float2 = 1,
    /// `vec4f`: the color `value` (sRGB red, green, blue, alpha), received premultiplied, in linear light.
    Color = 2,
}

/// One argument of a shader function.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaShaderArg {
    pub kind: VekaShaderArgKind,
    pub value: [f32; 4],
}

/// A WGSL function and its arguments. Everything is copied.
#[repr(C)]
pub struct VekaShader {
    /// The WGSL source (UTF-8).
    pub source: *const c_char,
    /// The function called; NULL: `effect`.
    pub function: *const c_char,
    /// The arguments after the fixed parameters, at most 8; may be NULL when `arg_count` is 0.
    pub args: *const VekaShaderArg,
    pub arg_count: usize,
}

/// # Safety
/// `shader` is NULL or a `VekaShader` whose pointers are valid during the call.
pub(crate) unsafe fn shader_of(shader: *const VekaShader, what: &str) -> Result<Shader, String> {
    // SAFETY: contract of the API.
    let s = unsafe { shader.as_ref() }.ok_or_else(|| format!("{what}: NULL shader"))?;
    // SAFETY: contract of the API.
    let mut shader = Shader::new(unsafe { string(s.source, what) }?);
    if !s.function.is_null() {
        // SAFETY: contract of the API.
        shader = shader.function(unsafe { string(s.function, what) }?);
    }
    if s.arg_count > MAX_SHADER_ARGS {
        return Err(format!("{what}: at most {MAX_SHADER_ARGS} arguments"));
    }
    if s.arg_count > 0 {
        if s.args.is_null() {
            return Err(format!("{what}: NULL args"));
        }
        // SAFETY: contract of the API.
        for a in unsafe { std::slice::from_raw_parts(s.args, s.arg_count) } {
            let [x, y, z, w] = a.value;
            shader = match a.kind {
                VekaShaderArgKind::Float => shader.float(x),
                VekaShaderArgKind::Float2 => shader.float2(x, y),
                VekaShaderArgKind::Color => shader.color(Color::rgba(x, y, z, w)),
            };
        }
    }
    Ok(shader)
}

/// Changes the color of each pixel of `element` with
/// `fn effect(position: vec2f, color: vec4f, …) -> vec4f`. Takes `element`.
///
/// # Safety
/// `element` comes from this API and was not consumed; `shader` as in `VekaShader`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_color_effect(
    element: *mut VekaElement,
    shader: *const VekaShader,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let element = unsafe { take(element) }?;
        // SAFETY: contract of the API.
        let shader = unsafe { shader_of(shader, "veka_color_effect") }?;
        Ok(boxed(element.color_effect(shader)))
    })
}

/// Moves the pixels of `element` with `fn effect(position: vec2f, …) -> vec2f`, which returns where each
/// pixel is read from, no farther than `max_x`, `max_y` points. Takes `element`.
///
/// # Safety
/// As `veka_color_effect`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_distortion_effect(
    element: *mut VekaElement,
    shader: *const VekaShader,
    max_x: f32,
    max_y: f32,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let element = unsafe { take(element) }?;
        // SAFETY: contract of the API.
        let shader = unsafe { shader_of(shader, "veka_distortion_effect") }?;
        Ok(boxed(element.distortion_effect(shader, Size::new(max_x, max_y))))
    })
}

/// Like `veka_color_effect`, where the function also reads the view around the pixel with
/// `layer(position)`, no farther than `max_x`, `max_y` points. Takes `element`.
///
/// # Safety
/// As `veka_color_effect`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_layer_effect(
    element: *mut VekaElement,
    shader: *const VekaShader,
    max_x: f32,
    max_y: f32,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let element = unsafe { take(element) }?;
        // SAFETY: contract of the API.
        let shader = unsafe { shader_of(shader, "veka_layer_effect") }?;
        Ok(boxed(element.layer_effect(shader, Size::new(max_x, max_y))))
    })
}
