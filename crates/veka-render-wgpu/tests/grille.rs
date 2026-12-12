//! A grid on screen: its cells are drawn in their columns, and a geometry reader draws at its size.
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
    p[0] > 200 && p[1] < 60 && p[2] < 60
}

fn blue(p: [u8; 4]) -> bool {
    p[2] > 200 && p[0] < 60 && p[1] < 60
}

#[test]
fn une_grille_et_un_lecteur_de_geometrie() {
    let gpu = match Gpu::headless() {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("no GPU, test skipped: {e:?}");
            return;
        }
    };
    let scale = 2.0;
    let cell = |c: Color, w: f32| Rectangle().fill(c).frame(w, 20);
    let view = VStack![alignment: Alignment::Leading, spacing: 10;
        GridWith(Alignment2D::LEADING, 10.0, 10.0, vec![
            GridRow(vec![cell(Color::hex(0xff0000), 60.0), cell(Color::hex(0x0000ff), 20.0)]),
            GridRow(vec![cell(Color::hex(0x0000ff), 20.0), cell(Color::hex(0xff0000), 40.0)]),
        ]),
        GeometryReader(|proxy| Rectangle().fill(Color::hex(0xff0000)).frame(proxy.size().width / 2.0, 20.0)).frame_height(20),
        Spacer(),
    ]
    .padding(20)
    .background(Color::White);
    let mut surface = Surface::new(view);
    surface.resize(Size::new(300.0, 200.0), scale);
    let list = surface.frame().clone();
    let (w, h) = (600, 400);
    let img = render_to_rgba(
        &gpu,
        &list,
        FrameInfo {
            width: w,
            height: h,
            scale,
        },
    );
    let at = |x: f32, y: f32| pixel(&img, w, scale, Point::new(x, y));
    // Row 1: red 20..80, blue at 90 (column 2 starts after the widest cell of column 1).
    assert!(red(at(70.0, 30.0)));
    assert!(blue(at(95.0, 30.0)));
    // Row 2: blue 20..40, then white up to the second column, red from 90.
    assert!(blue(at(30.0, 60.0)));
    assert!(!red(at(60.0, 60.0)) && !blue(at(60.0, 60.0)));
    assert!(red(at(120.0, 60.0)));
    // The reader is 260 wide: its rectangle covers 20..150.
    assert!(red(at(140.0, 90.0)));
    assert!(!red(at(160.0, 90.0)));
}
