//! Rich text on screen: a colored underline, a strikethrough and a view in the text.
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

/// Pixels of `rect` close to a pure color.
fn count(img: &[u8], width: u32, scale: f32, rect: Rect, pick: impl Fn([u8; 4]) -> bool) -> usize {
    let mut n = 0;
    let mut y = rect.y();
    while y < rect.max_y() {
        let mut x = rect.x();
        while x < rect.max_x() {
            if pick(pixel(img, width, scale, Point::new(x, y))) {
                n += 1;
            }
            x += 0.5;
        }
        y += 0.5;
    }
    n
}

#[test]
fn soulignes_et_symboles_dans_le_texte() {
    let gpu = match Gpu::headless() {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("pas de GPU, test ignoré : {e:?}");
            return;
        }
    };
    let scale = 2.0;
    let view = VStack![spacing: 20;
        Text("Souligné").font(Font::Title).underline_styled(LinePattern::Solid, Some(Color::Red)),
        Text("Barré").font(Font::Title).strikethrough_styled(LinePattern::Dash, Some(Color::Blue)),
        Text("Un ") + Text(Circle().fill(Color::Green).frame(16, 16)) + Text(" rond"),
        Spacer(),
    ]
    .padding(20)
    .background(Color::White);
    let mut surface = Surface::new(view);
    surface.resize(Size::new(300.0, 240.0), scale);
    let list = surface.frame().clone();
    let (w, h) = (600, 480);
    let img = render_to_rgba(
        &gpu,
        &list,
        FrameInfo {
            width: w,
            height: h,
            scale,
        },
    );
    let texts = surface.rects_of("Text");
    let red = |[r, g, b, _]: [u8; 4]| r > 200 && g < 120 && b < 120;
    let blue = |[r, _, b, _]: [u8; 4]| b > 200 && r < 120;
    let green = |[r, g, b, _]: [u8; 4]| g > 150 && r < 120 && b < 120;
    let under = texts[0];
    let lower = Rect::new(
        under.x(),
        under.y() + under.height() * 0.6,
        under.width(),
        under.height() * 0.4,
    );
    let upper = Rect::new(under.x(), under.y(), under.width(), under.height() * 0.5);
    assert!(
        count(&img, w, scale, lower, red) > 40,
        "a red underline under the text"
    );
    assert_eq!(count(&img, w, scale, upper, red), 0, "no red over it");
    assert!(count(&img, w, scale, texts[1], blue) > 20, "a blue strikethrough");
    let circle = surface.rects_of("Circle")[0];
    assert!(
        green(pixel(&img, w, scale, circle.center())),
        "the circle in the text"
    );
    assert!(circle.x() > texts[2].x() + 10.0);
}
