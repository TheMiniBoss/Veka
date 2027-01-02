//! A shader of the app over what is behind a view: the magnifier of the `backdrop` example.

use veka::prelude::*;
use veka_render_wgpu::{FrameInfo, Gpu, render_to_rgba_with_stats};

#[path = "../../veka/examples/backdrop.rs"]
#[allow(dead_code)]
mod backdrop;

#[test]
fn the_lens_enlarges_what_is_behind() {
    let Ok(gpu) = Gpu::headless() else {
        eprintln!("no GPU, test skipped");
        return;
    };
    // White lines 4 points wide every 20 points, on black.
    let scene = || {
        ZStack![
            Rectangle().fill(Color::Black),
            veka::ui::views::stack(
                Axis::Horizontal,
                Some(16.0),
                (0..10)
                    .map(|_| Rectangle().fill(Color::White).frame(4, 200))
                    .collect(),
            ),
            component(backdrop::lens),
        ]
    };
    let mut s = Surface::new(component(scene));
    s.resize(Size::new(200.0, 200.0), 1.0);
    let frame = FrameInfo {
        width: 200,
        height: 200,
        scale: 1.0,
    };
    let list = s.frame().clone();
    let (img, stats) = render_to_rgba_with_stats(&gpu, &list, frame);
    let errors = veka_graphics::take_shader_errors();
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(stats.effects, 1, "{stats:?}");
    // How many pixels of a row are white, between two places.
    let white = |y: usize, x: std::ops::Range<usize>| x.filter(|x| img[(y * 200 + x) * 4] > 128).count();
    // In the middle a line is 1.6 times as wide; outside the lens, as it was.
    assert_eq!(white(5, 80..100), 4);
    assert!((6..=7).contains(&white(100, 80..100)), "{}", white(100, 80..100));
}
