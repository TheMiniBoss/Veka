//! Shaders on a view, as SwiftUI's `.colorEffect`, `.distortionEffect` and `.layerEffect`.

use std::sync::Arc;

use veka_foundation::{Rect, Size};
use veka_graphics::{DrawCommand, Shader, ShaderEffect, ShaderKind};

use crate::element::Element;
use crate::primitive::{PaintCx, Primitive};

/// Paints its content through a shader of the app. Does not redo the layout.
#[derive(Clone, Debug, PartialEq)]
pub struct ShaderPrim {
    effect: Arc<ShaderEffect>,
}

impl Primitive for ShaderPrim {
    fn name(&self) -> &'static str {
        match self.effect.kind {
            ShaderKind::Color => "color_effect",
            ShaderKind::Distortion => "distortion_effect",
            ShaderKind::Layer => "layer_effect",
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        cx.list().push(DrawCommand::PushShader {
            effect: self.effect.clone(),
            rect,
        });
        cx.paint_children();
        cx.list().push(DrawCommand::PopGroup);
    }
}

impl Element {
    fn shader_effect(self, kind: ShaderKind, shader: Shader, max_sample_offset: Size) -> Element {
        self.wrap(ShaderPrim {
            effect: Arc::new(ShaderEffect {
                kind,
                shader,
                max_sample_offset,
            }),
        })
    }

    /// Changes the color of each pixel with a WGSL function
    /// `fn effect(position: vec2f, color: vec4f, …) -> vec4f` (the arguments of the [`Shader`] follow).
    /// `position` is in points from the view's top left corner; `color` is premultiplied, in linear light.
    pub fn color_effect(self, shader: Shader) -> Element {
        self.shader_effect(ShaderKind::Color, shader, Size::ZERO)
    }

    /// Moves the pixels with a WGSL function `fn effect(position: vec2f, …) -> vec2f`, which returns where
    /// each pixel is read from, no farther than `max_sample_offset`.
    pub fn distortion_effect(self, shader: Shader, max_sample_offset: Size) -> Element {
        self.shader_effect(ShaderKind::Distortion, shader, max_sample_offset)
    }

    /// Like [`color_effect`](Self::color_effect), where the function also reads the view around the pixel
    /// with `layer(position)`, no farther than `max_sample_offset` (blurs, outlines).
    pub fn layer_effect(self, shader: Shader, max_sample_offset: Size) -> Element {
        self.shader_effect(ShaderKind::Layer, shader, max_sample_offset)
    }
}
