//! What is behind a transparent window, given as an image: the materials bend it, and nothing else shows it.
//!
//! Without a GPU (not even a software one) the tests stop without failing.

mod glass;

use veka_foundation::{Color, Rect};
use veka_graphics::{
    AbstractWavesMaterial, BackdropEffect, Behind, BlurEffect, DrawList, Image, MaterialEffect, MaterialKind,
    Shape,
};
use veka_render_wgpu::{FrameInfo, Gpu, OffscreenRenderer, render_to_rgba_with_stats};

const SIDE: u32 = 128;
const FRAME: FrameInfo = FrameInfo {
    width: SIDE,
    height: SIDE,
    scale: 1.0,
};

/// A desktop twice as large as the window: its left half is red, its right half green.
fn desktop() -> Image {
    let side = SIDE * 2;
    let pixels = (0..side * side)
        .flat_map(|i| {
            if i % side < side / 2 {
                [255, 0, 0, 255]
            } else {
                [0, 255, 0, 255]
            }
        })
        .collect();
    Image::from_rgba(side, side, pixels).unwrap()
}

/// The window at `x` on that desktop, with `effect` in its middle half.
fn window(image: &Image, x: f32, effect: BackdropEffect) -> DrawList {
    let mut list = DrawList::new();
    let side = SIDE as f32 * 2.0;
    list.behind = Some(Behind {
        around: None,
        image: image.clone(),
        rect: Rect::new(-x, 0.0, side, side),
    });
    list.backdrop(Shape::Rectangle, Rect::new(32.0, 32.0, 64.0, 64.0), effect);
    list
}

fn px(img: &[u8], x: u32, y: u32) -> [u8; 4] {
    let i = ((y * SIDE + x) * 4) as usize;
    [img[i], img[i + 1], img[i + 2], img[i + 3]]
}

fn blur() -> BackdropEffect {
    BackdropEffect::Blur(BlurEffect {
        radius: 4.0,
        tint_amount: 0.0,
        saturation: 1.0,
        ..BlurEffect::default()
    })
}

#[test]
fn a_material_shows_what_is_behind_the_window() {
    let Ok(gpu) = Gpu::headless() else { return };
    let image = desktop();
    let show = |x, effect| render_to_rgba_with_stats(&gpu, &window(&image, x, effect), FRAME).0;
    let img = show(0.0, blur());
    assert_eq!(px(&img, 64, 64), [255, 0, 0, 255]);
    // Outside the material, the window stays transparent.
    assert_eq!(px(&img, 8, 8), [0; 4]);
    // The window moved by half the desktop: its other half is behind.
    assert_eq!(px(&show(128.0, blur()), 64, 64), [0, 255, 0, 255]);
    // The edge between the halves is where it is on the screen.
    let img = show(64.0, blur());
    assert!(px(&img, 40, 64)[0] > 250 && px(&img, 88, 64)[1] > 250);
    // Past the edge of the picture, nothing.
    let gone = show(1000.0, blur());
    assert_eq!(px(&gone, 64, 64)[3], 0);
}

#[test]
fn glass_and_waves_read_it_too() {
    let Ok(gpu) = Gpu::headless() else { return };
    let image = desktop();
    let waves = MaterialEffect::new(MaterialKind::AbstractWaves(AbstractWavesMaterial::default()));
    for effect in [
        glass::drawn(glass::Glass::CLEAR, Vec::new()),
        BackdropEffect::Material(Box::new(waves)),
    ] {
        let img = render_to_rgba_with_stats(&gpu, &window(&image, 64.0, effect), FRAME).0;
        let (left, right) = (px(&img, 44, 64), px(&img, 84, 64));
        assert_eq!((left[3], right[3]), (255, 255));
        assert!(left[0] > left[1] && right[1] > right[0], "{left:?} {right:?}");
        assert_eq!(px(&img, 8, 8), [0; 4]);
    }
}

#[test]
fn what_the_window_draws_is_over_it() {
    let Ok(gpu) = Gpu::headless() else { return };
    let mut list = DrawList::new();
    list.fill(
        Shape::Rectangle,
        Rect::new(0.0, 0.0, 128.0, 128.0),
        Color::rgb(0.0, 0.0, 1.0),
    );
    let under = window(&desktop(), 0.0, blur());
    list.append(&under);
    assert_eq!(list.behind, under.behind);
    let mut r = OffscreenRenderer::new(gpu);
    assert_eq!(px(&r.render_rgba(&list, FRAME), 64, 64), [0, 0, 255, 255]);
    // The next list of the same renderer, without it.
    list.clear();
    list.backdrop(Shape::Rectangle, Rect::new(32.0, 32.0, 64.0, 64.0), blur());
    assert_eq!(px(&r.render_rgba(&list, FRAME), 64, 64)[3], 0);
}
