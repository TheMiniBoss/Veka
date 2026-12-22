//! The app's shaders (`DrawCommand::PushShader`): color, distortion and layer effects, the arguments, and a
//! source that does not compile.
//!
//! Without a GPU (nor a software one such as lavapipe or WARP), the tests stop without failing.

use std::sync::Arc;

use veka_foundation::{Color, Rect, Size};
use veka_graphics::{DrawCommand, DrawList, Shader, ShaderEffect, ShaderKind, Shape, take_shader_errors};
use veka_render_wgpu::{FrameInfo, Gpu, render_to_rgba_with_stats};

fn gpu() -> Option<Gpu> {
    match Gpu::headless() {
        Ok(g) => Some(g),
        Err(e) => {
            eprintln!("no GPU, test skipped: {e:?}");
            None
        }
    }
}

const W: u32 = 64;
const H: u32 = 32;

fn px(img: &[u8], x: u32, y: u32) -> [u8; 4] {
    let i = ((y * W + x) * 4) as usize;
    [img[i], img[i + 1], img[i + 2], img[i + 3]]
}

fn close(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(&b).all(|(x, y)| (*x as i32 - *y as i32).abs() <= 2)
}

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

/// Draws a red square (x 16..48) on blue, under `effect`.
fn draw(gpu: &Gpu, kind: ShaderKind, shader: Shader, offset: f32, scale: f32) -> Vec<u8> {
    let mut l = DrawList::new();
    let s = 1.0 / scale;
    l.fill(
        Shape::Rectangle,
        Rect::new(0.0, 0.0, W as f32 * s, H as f32 * s),
        Color::rgb(0.0, 0.0, 1.0),
    );
    let rect = Rect::new(16.0 * s, 0.0, 32.0 * s, H as f32 * s);
    l.push(DrawCommand::PushShader {
        effect: Arc::new(ShaderEffect {
            kind,
            shader,
            max_sample_offset: Size::new(offset, offset),
        }),
        rect,
    });
    l.fill(Shape::Rectangle, rect, Color::rgb(1.0, 0.0, 0.0));
    l.push(DrawCommand::PopGroup);
    let frame = FrameInfo {
        width: W,
        height: H,
        scale,
    };
    render_to_rgba_with_stats(gpu, &l, frame).0
}

#[test]
fn a_color_effect_changes_the_pixels_of_the_view_only() {
    let Some(gpu) = gpu() else { return };
    let swap = Shader::new("fn effect(position: vec2f, color: vec4f) -> vec4f { return color.brga; }");
    // `brga` turns red into green.
    let img = draw(&gpu, ShaderKind::Color, swap, 0.0, 1.0);
    assert!(close(px(&img, 32, 16), GREEN), "{:?}", px(&img, 32, 16));
    assert!(close(px(&img, 4, 16), BLUE));
    assert_eq!(take_shader_errors(), Vec::<String>::new());
}

#[test]
fn the_position_and_the_arguments_reach_the_function_in_points() {
    let Some(gpu) = gpu() else { return };
    let split = Shader::new(
        "fn split(position: vec2f, color: vec4f, at: f32, size: vec2f, tint: vec4f) -> vec4f {
    if (position.x < at && view_size().x == size.x) { return tint * color.a; }
    return color;
}",
    )
    .function("split")
    .float(8.0)
    .float2(16.0, 16.0)
    .color(Color::rgb(0.0, 1.0, 0.0));
    // Two pixels per point: the view is 16 points wide, split at 8.
    let img = draw(&gpu, ShaderKind::Color, split, 0.0, 2.0);
    assert!(close(px(&img, 24, 16), GREEN), "{:?}", px(&img, 24, 16));
    assert!(close(px(&img, 40, 16), RED), "{:?}", px(&img, 40, 16));
    assert!(close(px(&img, 8, 16), BLUE), "{:?}", px(&img, 8, 16));
}

#[test]
fn a_distortion_moves_the_view_and_may_leave_it() {
    let Some(gpu) = gpu() else { return };
    let shift =
        Shader::new("fn effect(position: vec2f, by: f32) -> vec2f { return position - vec2f(by, 0.0); }")
            .float(8.0);
    let img = draw(&gpu, ShaderKind::Distortion, shift, 8.0, 1.0);
    assert!(close(px(&img, 20, 16), BLUE), "{:?}", px(&img, 20, 16));
    assert!(close(px(&img, 32, 16), RED), "{:?}", px(&img, 32, 16));
    assert!(close(px(&img, 52, 16), RED), "{:?}", px(&img, 52, 16));
    assert!(close(px(&img, 60, 16), BLUE), "{:?}", px(&img, 60, 16));
}

#[test]
fn a_layer_effect_reads_around_the_pixel() {
    let Some(gpu) = gpu() else { return };
    // A green outline: where the view is empty but one of its pixels is near.
    let outline = Shader::new(
        "fn effect(position: vec2f, color: vec4f) -> vec4f {
    if (color.a < 0.5 && (layer(position + vec2f(4.0, 0.0)).a > 0.5 || layer(position - vec2f(4.0, 0.0)).a > 0.5)) {
        return vec4f(0.0, 1.0, 0.0, 1.0);
    }
    return color;
}",
    );
    let img = draw(&gpu, ShaderKind::Layer, outline, 4.0, 1.0);
    assert!(close(px(&img, 14, 16), GREEN), "{:?}", px(&img, 14, 16));
    assert!(close(px(&img, 32, 16), RED), "{:?}", px(&img, 32, 16));
    assert!(close(px(&img, 50, 16), GREEN), "{:?}", px(&img, 50, 16));
    assert!(close(px(&img, 58, 16), BLUE), "{:?}", px(&img, 58, 16));
}

#[test]
fn a_broken_shader_draws_the_view_as_it_is_and_says_why_once() {
    let Some(gpu) = gpu() else { return };
    let broken = Shader::new("fn effect(position: vec2f, color: vec4f) -> vec4f {\n    return colour;\n}");
    let img = draw(&gpu, ShaderKind::Color, broken.clone(), 0.0, 1.0);
    assert!(close(px(&img, 32, 16), RED), "{:?}", px(&img, 32, 16));
    let errors = take_shader_errors();
    assert_eq!(errors.len(), 1, "{errors:?}");
    // The line of the app's source.
    assert!(
        errors[0].contains("colour") && errors[0].contains(":2:"),
        "{}",
        errors[0]
    );
    // A wrong argument type is an error too, not a crash.
    let wrong =
        Shader::new("fn effect(position: vec2f, color: vec4f, k: f32) -> vec4f { return color * k; }")
            .float2(1.0, 1.0);
    let img = draw(&gpu, ShaderKind::Color, wrong, 0.0, 1.0);
    assert!(close(px(&img, 32, 16), RED), "{:?}", px(&img, 32, 16));
    assert_eq!(take_shader_errors().len(), 1);
}
