//! The menu bar drawn by Veka: a menu opens under its title, over the red view under it.
//!
//! Without a GPU (not even a software one like lavapipe or WARP), the test stops without failing.

use veka::prelude::*;
use veka::ui::{InputEvent, PointerButton};
use veka_render_wgpu::{FrameInfo, Gpu, render_to_rgba};

fn pixel(img: &[u8], width: u32, p: Point) -> [u8; 4] {
    let i = ((p.y as u32 * width + p.x as u32) * 4) as usize;
    [img[i], img[i + 1], img[i + 2], img[i + 3]]
}

fn red(p: [u8; 4]) -> bool {
    p[0] > 200 && p[1] < 60 && p[2] < 60
}

#[test]
fn un_menu_s_ouvre_sous_son_titre() {
    let gpu = match Gpu::headless() {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("no GPU, test skipped: {e:?}");
            return;
        }
    };
    let view = VStack![spacing: 0;
        HStack![MenuBarWith(false), Spacer()].frame_height(32),
        Rectangle().fill(Color::hex(0xff0000)),
    ]
    .into_element()
    .commands(vec![CommandMenu(
        "Tools",
        vec![Button("Count words", || {}), Button("Sort lines", || {})],
    )]);
    let mut s = Surface::new(view);
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    let frame = FrameInfo {
        width: 400,
        height: 300,
        scale: 1.0,
    };
    let texts = s.texts();
    let i = texts.iter().position(|t| t == "Tools").expect("the title");
    let title = s.rects_of("Text")[i];
    let under = Point::new(title.x() + 20.0, title.max_y() + 30.0);
    let img = render_to_rgba(&gpu, &s.frame().clone(), frame);
    assert!(red(pixel(&img, 400, under)), "closed: the red view");
    for down in [true, false] {
        let position = title.center();
        s.handle(if down {
            InputEvent::PointerDown {
                position,
                button: PointerButton::Primary,
            }
        } else {
            InputEvent::PointerUp {
                position,
                button: PointerButton::Primary,
            }
        });
    }
    // The menu grows out of its title: a second of frames.
    for i in 1..=60 {
        s.frame_at(veka::foundation::Instant::from_nanos(i * 16_666_667));
    }
    let img = render_to_rgba(&gpu, &s.frame().clone(), frame);
    if let Ok(dir) = std::env::var("VEKA_DUMP_DIR") {
        std::fs::write(format!("{dir}/menu-bar.rgba"), &img).unwrap();
    }
    let p = pixel(&img, 400, under);
    assert!(!red(p), "open: the menu covers it {p:?}");
}
