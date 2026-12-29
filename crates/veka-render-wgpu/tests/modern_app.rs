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

/// Seen on a real Mac: its waves, at their default speed, took every picture of the display with nobody there.
#[test]
fn the_app_to_copy_does_not_take_every_frame_at_rest() {
    let at = |t: f64| veka::foundation::Instant::from_nanos((t * 1e9) as u64);
    let mut s = Surface::new(modern_app::app());
    s.resize(Size::new(900.0, 640.0), 1.0);
    for i in 0..300 {
        s.frame_at(at(1.0 + f64::from(i) / 60.0));
    }
    assert!(!s.needs_frame_now());
    assert!(s.frame_at(at(6.0)).waves.flowing, "it still flows");
}
