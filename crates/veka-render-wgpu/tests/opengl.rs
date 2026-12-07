//! The OpenGL backend of wgpu (the one an OpenGL host such as SFML would use): do our shaders
//! (SDF shapes, glass, blur, blend modes, text, images) compile in GLSL, and does the picture look like
//! the one drawn with the native backend?
//!
//! Without an OpenGL driver (EGL), the test stops without failing.

use veka::prelude::*;
use veka_render_wgpu::{FrameInfo, Gpu, render_to_rgba};

#[path = "../../veka/examples/verre.rs"]
#[allow(dead_code)]
mod verre;

#[test]
fn opengl_draws_like_the_native_backend() {
    let Ok(native) = Gpu::headless() else {
        eprintln!("no GPU, test skipped");
        return;
    };
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::GL,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let Ok(gl) = pollster::block_on(Gpu::new(instance, None)) else {
        eprintln!("no OpenGL adapter, test skipped");
        return;
    };
    eprintln!("OpenGL adapter: {:?}", gl.adapter.get_info());
    assert_eq!(gl.adapter.get_info().backend, wgpu::Backend::Gl);

    let scale = 1.0;
    let frame = FrameInfo {
        width: 900,
        height: 560,
        scale,
    };
    let mut surface = Surface::new(component(verre::vue));
    surface.resize(Size::new(900.0, 560.0), scale);
    let list = surface.frame().clone();
    let a = render_to_rgba(&native, &list, frame);
    let b = render_to_rgba(&gl, &list, frame);
    assert_eq!(a.len(), b.len());
    let mut sum = 0u64;
    let mut worst = 0u8;
    for (x, y) in a.iter().zip(&b) {
        let d = x.abs_diff(*y);
        sum += u64::from(d);
        worst = worst.max(d);
    }
    let mean = sum as f64 / a.len() as f64;
    eprintln!("mean difference {mean:.3}, worst {worst}");
    assert!(mean < 2.0, "mean difference {mean}");
}
