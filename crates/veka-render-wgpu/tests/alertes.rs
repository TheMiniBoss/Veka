//! An alert on screen: drawn over its view, which stays visible, its destructive button in red.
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

/// The red of the theme, which a prominent button may shade towards orange.
fn reddish(p: [u8; 4]) -> bool {
    let [r, g, b, _] = p.map(i32::from);
    r > 180 && r > g + 60 && r > b + 100
}

#[test]
fn une_alerte_et_son_bouton_rouge() {
    let gpu = match Gpu::headless() {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("no GPU, test skipped: {e:?}");
            return;
        }
    };
    let scale = 2.0;
    let view = component(|| {
        // A black square at the top of the view, away from the alert.
        VStack![alignment: Alignment::Leading;
            Rectangle().fill(Color::Black).frame(40, 40),
            Spacer(),
        ]
        .padding(10)
        .frame(400, 300)
        .background(Color::White)
        .alert(
            "Empty the trash?",
            State::new(true),
            vec![
                AlertAction::destructive("Empty", || {}),
                AlertAction::cancel("Cancel"),
            ],
            Some("You can't undo this."),
        )
    });
    let mut surface = Surface::new(view);
    surface.resize(Size::new(400.0, 300.0), scale);
    // A second of frames: the alert has finished growing.
    for i in 0..60u64 {
        surface.frame_at(veka::foundation::Instant::from_nanos(i * 16_666_667));
    }
    let list = surface
        .frame_at(veka::foundation::Instant::from_nanos(60 * 16_666_667))
        .clone();
    let texts = surface.texts();
    let i = texts.iter().position(|t| t == "Empty").expect("the button");
    let empty = surface.rects_of("Text")[i];
    let j = texts.iter().position(|t| t == "Cancel").expect("the button");
    let cancel = surface.rects_of("Text")[j];
    let (w, h) = (800, 600);
    let img = render_to_rgba(
        &gpu,
        &list,
        FrameInfo {
            width: w,
            height: h,
            scale,
        },
    );
    if let Ok(d) = std::env::var("VEKA_DUMP_DIR") {
        std::fs::write(format!("{d}/alert.rgba"), &img).unwrap(); // 800 × 600
    }
    let at = |p: Point| pixel(&img, w, scale, p);
    // The destructive button is filled with red, just beside its title; the Cancel one is not.
    let beside = |r: Rect| Point::new(r.x() - 3.0, r.y() + r.height() * 0.5);
    assert!(reddish(at(beside(empty))), "{:?}", at(beside(empty)));
    assert!(!reddish(at(beside(cancel))), "{:?}", at(beside(cancel)));
    // The two buttons side by side, as an alert with two buttons.
    assert!((empty.center().y - cancel.center().y).abs() < 1.0);
    // The view stays behind the alert (dimmed): an alert does not grow out of a large view.
    let corner = at(Point::new(200.0, 30.0));
    assert!(corner[0] < 60, "{corner:?}");
}
