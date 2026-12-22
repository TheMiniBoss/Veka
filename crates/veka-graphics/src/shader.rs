//! Shaders written by the app, run on a view (`.color_effect`, `.distortion_effect`, `.layer_effect`), as
//! SwiftUI's `ShaderLibrary`. The source is WGSL; the renderer draws the view in a layer, then runs the
//! function on it.

use std::cell::RefCell;
use std::sync::Arc;

use veka_foundation::{Color, Size};

/// Arguments a shader takes at most.
pub const MAX_SHADER_ARGS: usize = 8;

/// One argument of a shader function, after its fixed parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShaderArg {
    /// `f32`.
    Float(f32),
    /// `vec2f`: a size, a point.
    Float2(f32, f32),
    /// `vec4f`: the color, premultiplied, in linear light.
    Color(Color),
}

/// A WGSL function and the values of its arguments.
#[derive(Clone, Debug, PartialEq)]
pub struct Shader {
    /// The WGSL source, which may hold several functions and helpers.
    pub source: Arc<str>,
    /// The function called.
    pub function: Arc<str>,
    pub args: Vec<ShaderArg>,
}

impl Shader {
    /// The function `effect` of `source`.
    pub fn new(source: impl Into<Arc<str>>) -> Shader {
        Shader {
            source: source.into(),
            function: "effect".into(),
            args: Vec::new(),
        }
    }

    /// Calls another function of the source.
    pub fn function(mut self, name: impl Into<Arc<str>>) -> Shader {
        self.function = name.into();
        self
    }

    /// One more argument, of type `f32`.
    pub fn float(mut self, value: f32) -> Shader {
        self.args.push(ShaderArg::Float(value));
        self
    }

    /// One more argument, of type `vec2f`.
    pub fn float2(mut self, x: f32, y: f32) -> Shader {
        self.args.push(ShaderArg::Float2(x, y));
        self
    }

    /// One more argument, of type `vec4f`.
    pub fn color(mut self, color: Color) -> Shader {
        self.args.push(ShaderArg::Color(color));
        self
    }
}

/// What the function does with the pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShaderKind {
    /// `fn effect(position: vec2f, color: vec4f, …) -> vec4f`: the new color of each pixel.
    Color,
    /// `fn effect(position: vec2f, …) -> vec2f`: where each pixel is read from.
    Distortion,
    /// As `Color`, and the function reads the view around the pixel with `layer(position)`.
    Layer,
}

/// A shader on a view.
#[derive(Clone, Debug, PartialEq)]
pub struct ShaderEffect {
    pub kind: ShaderKind,
    pub shader: Shader,
    /// How far around the view the effect draws.
    pub max_sample_offset: Size,
}

thread_local! {
    static ERRORS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// The renderer reports a shader that does not compile, at each frame that uses it (kept once).
pub fn report_shader_error(message: &str) {
    ERRORS.with(|e| {
        let mut e = e.borrow_mut();
        if !e.iter().any(|m| m == message) {
            e.push(message.to_owned());
        }
    });
}

/// The errors of the shaders used since the last call (of this thread), for the app to show.
pub fn take_shader_errors() -> Vec<String> {
    ERRORS.with(|e| std::mem::take(&mut *e.borrow_mut()))
}
