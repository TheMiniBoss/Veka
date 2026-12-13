//! The controls of lot 5 on screen: a progress bar half filled, a gauge, the groups of a grouped form.
//!
//! Without a GPU (not even a software one like lavapipe or WARP), the test stops without failing.

use veka::prelude::*;
use veka_render_wgpu::{FrameInfo, Gpu, render_to_rgba};

fn pixel(img: &[u8], width: u32, scale: f32, p: Point) -> [u8; 4] {
    let x = (p.x * scale) as u32;
    let y = (p.y * scale) as u32;
    let i = ((y * width + x) * 4) as usize;
    [img[i], img[i + 1], img[i + 2], img[i + 3]]
}

fn red(p: [u8; 4]) -> bool {
    p[0] > 200 && p[1] < 80 && p[2] < 80
}

#[test]
fn une_barre_une_jauge_et_un_form_groupe() {
    let gpu = match Gpu::headless() {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("no GPU, test skipped: {e:?}");
            return;
        }
    };
    let scale = 2.0;
    let view = VStack![alignment: Alignment::Leading, spacing: 20;
        ProgressViewValue(0.5, 1.0).frame_width(200),
        Gauge(0.25, 0.0..=1.0).frame_width(200),
        Form(vec![Text("Row")]).form_style(FormStyle::Grouped).frame_width(200),
        Spacer(),
    ]
    .tint(Color::hex(0xff0000))
    .padding(20)
    .background(Color::White);
    let mut surface = Surface::new(view);
    surface.resize(Size::new(300.0, 300.0), scale);
    let list = surface.frame().clone();
    let bar = surface.rects_of("ProgressView")[0];
    let gauge = surface.rects_of("Gauge")[0];
    let form = surface.rects_of("Form")[0];
    let (w, h) = (600, 600);
    let img = render_to_rgba(
        &gpu,
        &list,
        FrameInfo {
            width: w,
            height: h,
            scale,
        },
    );
    let at = |p: Point| pixel(&img, w, scale, p);
    let mid = |r: Rect, f: f32| Point::new(r.x() + r.width() * f, r.y() + r.height() * 0.5);
    // The bar: the accent up to the middle, the track after.
    assert!(red(at(mid(bar, 0.25))), "{:?}", at(mid(bar, 0.25)));
    assert!(!red(at(mid(bar, 0.75))), "{:?}", at(mid(bar, 0.75)));
    // The gauge: filled up to a quarter (its bar is at the top, it has no label).
    let g = Rect::new(gauge.x(), gauge.y(), gauge.width(), 6.0);
    assert!(red(at(mid(g, 0.1))), "{:?}", at(mid(g, 0.1)));
    assert!(!red(at(mid(g, 0.6))));
    // The grouped form: a gray group behind its row, white around it.
    let inside = at(Point::new(form.x() + 4.0, form.y() + form.height() * 0.5));
    assert!(inside[0] < 250 && inside[0] > 150, "{inside:?}");
    let outside = at(Point::new(form.x() - 6.0, form.y() + form.height() * 0.5));
    assert!(outside[0] > 250, "{outside:?}");
}
