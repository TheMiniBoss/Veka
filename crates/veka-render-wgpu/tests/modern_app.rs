//! The Rust app of the Modern apps guideline (`cargo run --example modern_app`), which AIs copy: it draws, and follows
//! the rules a running app is checked for.

#[path = "../../veka/examples/modern_app.rs"]
#[allow(dead_code)]
mod modern_app;

use veka::prelude::*;

#[test]
fn the_app_to_copy_draws_and_follows_the_rules() {
    let mut s = Surface::new(modern_app::app());
    s.resize(Size::new(900.0, 640.0), 1.0);
    for _ in 0..5 {
        s.frame();
    }
    assert_eq!(s.design_check(&[]), vec![]);
    let list = s.frame().clone();
    if let Ok(gpu) = veka_render_wgpu::Gpu::headless() {
        let frame = veka_render_wgpu::FrameInfo {
            width: 900,
            height: 640,
            scale: 1.0,
        };
        let img = veka_render_wgpu::render_to_rgba(&gpu, &list, frame);
        if let Ok(dir) = std::env::var("VEKA_DUMP_DIR") {
            std::fs::write(format!("{dir}/modern-app.rgba"), &img).unwrap();
        }
    }
}
