//! Color emoji on screen: an emoji keeps its own colors, whatever the color of its text.
//!
//! Without a GPU (not even a software one) or without a color emoji font, the tests stop without failing.

use veka::foundation::{Color, Point};
use veka::graphics::DrawList;
use veka::text::{TextStyle, TextSystem};
use veka_render_wgpu::{FrameInfo, Gpu, render_to_rgba};

const SIDE: u32 = 64;

/// The color emoji font of the system running the test: CBDT bitmaps (Linux), sbix bitmaps (macOS) or
/// COLR layers (Windows).
fn emoji_font() -> Option<Vec<u8>> {
    [
        "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf",
        "/System/Library/Fonts/Apple Color Emoji.ttc",
        "C:\\Windows\\Fonts\\seguiemj.ttf",
    ]
    .iter()
    .find_map(|path| std::fs::read(path).ok())
}

/// "😀" drawn in a black text of the given opacity, as RGBA pixels.
fn grinning_face(alpha: f32) -> Option<Vec<u8>> {
    let gpu = match Gpu::headless() {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("pas de GPU, test ignoré : {e:?}");
            return None;
        }
    };
    let mut text = TextSystem::new();
    let family = text
        .register_font_data(std::sync::Arc::new(emoji_font()?))
        .remove(0);
    let style = TextStyle {
        family: Some(family.into()),
        size: 40.0,
        color: Color::Black.opacity(alpha),
        ..Default::default()
    };
    let mut list = DrawList::new();
    text.layout("😀", &style, None)
        .draw(&mut list, Point::new(4.0, 4.0));
    Some(render_to_rgba(
        &gpu,
        &list,
        FrameInfo {
            width: SIDE,
            height: SIDE,
            scale: 1.0,
        },
    ))
}

#[test]
fn an_emoji_keeps_its_colors() {
    let Some(img) = grinning_face(1.0) else { return };
    // The yellow of the face.
    let yellow = img
        .chunks_exact(4)
        .filter(|p| p[0] > 180 && p[1] > 120 && p[2] < 110 && p[3] > 200)
        .count();
    assert!(yellow > 300, "{yellow} yellow pixels");
}

#[test]
fn an_emoji_follows_the_opacity_of_its_text() {
    let Some(img) = grinning_face(0.5) else { return };
    let most = img.chunks_exact(4).map(|p| p[3]).max().unwrap();
    assert!((120..=136).contains(&most), "alpha {most}");
}
