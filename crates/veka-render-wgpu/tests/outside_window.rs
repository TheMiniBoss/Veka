//! A menu shown out of its window: its picture starts at the corner of its own frame, whole, on a clear ground.
//!
//! Without a GPU (not even a software one like lavapipe or WARP), the test stops without failing.

use veka::prelude::*;
use veka::ui::{InputEvent, PointerButton};
use veka_render_wgpu::{FrameInfo, Gpu, render_to_rgba};

#[test]
fn a_menu_out_of_its_window_is_drawn_whole() {
    let gpu = match Gpu::headless() {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("no GPU, test skipped: {e:?}");
            return;
        }
    };
    for (style, name) in [
        (ControlStyle::AbstractWaves, "waves"),
        (ControlStyle::Classic, "plain"),
    ] {
        let lines = |n: usize| {
            (0..n)
                .map(|i| Button(format!("Line {i}"), || {}))
                .collect::<Vec<_>>()
        };
        let mut s = Surface::new(Menu("Open", lines(7)));
        s.set_control_style(style);
        s.resize(Size::new(400.0, 60.0), 2.0);
        s.set_overlay_area(Some(Rect::new(-500.0, -780.0, 1440.0, 852.0)));
        s.frame();
        let at = Point::new(200.0, 30.0);
        let button = PointerButton::Primary;
        s.handle(InputEvent::PointerDown { position: at, button });
        s.handle(InputEvent::PointerUp { position: at, button });
        for i in 0..90u64 {
            s.frame_at(veka_foundation::Instant::from_nanos(i * 1_000_000_000 / 60));
        }
        let out = &s.outside()[0];
        let scale = 2.0;
        let (w, h) = (
            (out.frame().width() * scale) as u32,
            (out.frame().height() * scale) as u32,
        );
        let frame = FrameInfo {
            width: w,
            height: h,
            scale,
        };
        let img = render_to_rgba(&gpu, out.draw_list(), frame);
        if let Ok(dir) = std::env::var("VEKA_DUMP_DIR") {
            std::fs::write(format!("{dir}/outside_{name}_{w}x{h}.rgba"), &img).expect("write");
        }
        let alpha = |x: u32, y: u32| img[((y * w + x) * 4 + 3) as usize];
        // Clear at the corners, solid in the menu, from its first line to the last.
        for (x, y) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)] {
            assert!(alpha(x, y) < 8, "{name}: {}", alpha(x, y));
        }
        for row in s.rects_of("MenuItem") {
            let p = row.center() - out.frame().origin;
            let a = alpha((p.x * scale) as u32, (p.y * scale) as u32);
            assert!(a > 200, "{name}: {a}");
        }
    }
}
