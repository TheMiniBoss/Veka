//! Symbols drawn on the GPU: strokes, fills, cut-outs and translucent layers.
//!
//! Without a GPU (not even a software one), the test stops without failing. `VEKA_DUMP_DIR` writes the
//! sheet as raw RGBA (`symbols.rgba`, 640 × 520) to look at.

use veka::ui::prelude::*;
use veka_render_wgpu::{FrameInfo, Gpu, render_to_rgba};

const W: u32 = 640;
const H: u32 = 520;

const NAMES: [&str; 8] = [
    "star.fill",
    "wifi",
    "checkmark.circle",
    "heart.fill",
    "speaker.wave.3",
    "trash",
    "cloud.rain",
    "brand.github",
];

fn row(f: impl Fn(Element) -> Element) -> Element {
    let items: Vec<Element> = NAMES.iter().map(|n| f(SystemImage(*n))).collect();
    stack(Axis::Horizontal, Some(24.0), items)
}

fn sheet() -> Element {
    let weights: Vec<Element> = [100.0, 300.0, 400.0, 600.0, 800.0, 900.0]
        .into_iter()
        .map(|w| SystemImage("gearshape").font_weight(Weight(w)))
        .collect();
    let values: Vec<Element> = [0.0, 0.3, 0.6, 1.0]
        .into_iter()
        .map(|v| SystemImage("wifi").variable_value(v))
        .chain([0.0, 0.3, 0.6, 1.0].into_iter().map(|v| {
            SystemImage("wifi")
                .variable_value(v)
                .symbol_variable_value_mode(SymbolVariableValueMode::Draw)
        }))
        .collect();
    let variants: Vec<Element> = [
        "bell",
        "bell.fill",
        "bell.slash",
        "bell.circle",
        "bell.circle.fill",
        "airplane.square.fill",
        "brand.github.slash",
        "person.crop.circle",
    ]
    .into_iter()
    .map(SystemImage)
    .collect();
    VStack![spacing: 14;
        row(|s| s),
        row(|s| s.symbol_rendering_mode(SymbolRenderingMode::Hierarchical).foreground(Color::Blue)),
        row(|s| s.symbol_rendering_mode(SymbolRenderingMode::Palette).foreground_style2(Color::Purple, Color::Orange)),
        row(|s| s.symbol_rendering_mode(SymbolRenderingMode::Multicolor)),
        row(|s| s.symbol_color_rendering_mode(SymbolColorRenderingMode::Gradient).foreground(Color::Teal)),
        stack(Axis::Horizontal, Some(24.0), weights),
        stack(Axis::Horizontal, Some(24.0), values).foreground(Color::Blue),
        stack(Axis::Horizontal, Some(24.0), variants),
    ]
    .font(Font::Title)
    .padding(16)
    .background(Color::White)
}

#[test]
fn symbols_are_drawn() {
    let Ok(gpu) = Gpu::headless() else {
        eprintln!("no GPU, test skipped");
        return;
    };
    let mut s = Surface::new(sheet());
    s.resize(Size::new(W as f32, H as f32), 1.0);
    let list = s.frame().clone();
    let img = render_to_rgba(
        &gpu,
        &list,
        FrameInfo {
            width: W,
            height: H,
            scale: 1.0,
        },
    );
    if let Ok(dir) = std::env::var("VEKA_DUMP_DIR") {
        std::fs::write(format!("{dir}/symbols.rgba"), &img).unwrap();
    }
    // The filled star: its middle is dark, the corner of its square is white.
    let star = s.rects_of("SystemImage")[0];
    let px = |x: f32, y: f32| {
        let i = ((y as u32 * W + x as u32) * 4) as usize;
        [img[i], img[i + 1], img[i + 2]]
    };
    let c = star.center();
    assert!(px(c.x, c.y).iter().all(|v| *v < 80), "{:?}", px(c.x, c.y));
    assert!(px(star.x() + 1.0, star.y() + 1.0).iter().all(|v| *v > 240));
}

const EFFECTS: [(&str, &str); 12] = [
    ("bell", "bounce"),
    ("heart.fill", "pulse"),
    ("wifi", "variableColor.iterative"),
    ("magnifyingglass", "scale.up"),
    ("star.fill", "disappear"),
    ("bell", "wiggle"),
    ("propeller", "rotate.byLayer"),
    ("gearshape", "rotate"),
    ("heart", "breathe"),
    ("signature", "drawOn"),
    ("pencil", "drawOff"),
    ("square.and.pencil", "drawOn.individually"),
];

fn effects(value: u32) -> Element {
    let items: Vec<Element> = EFFECTS
        .iter()
        .map(|(name, effect)| {
            SystemImage(*name).symbol_effect_value(SymbolEffect::from_name(effect).unwrap(), value)
        })
        .collect();
    stack(Axis::Vertical, Some(12.0), items)
        .symbol_rendering_mode(SymbolRenderingMode::Hierarchical)
        .foreground(Color::Blue)
        .font(Font::Title)
        .padding(12)
        .background(Color::White)
}

/// A film of the effects: one strip per instant. `VEKA_DUMP_DIR` writes `effects-<i>.rgba` (80 × 600).
#[test]
fn symbol_effects_move_on_the_gpu() {
    let Ok(gpu) = Gpu::headless() else {
        eprintln!("no GPU, test skipped");
        return;
    };
    let (w, h) = (80u32, 600u32);
    let at = |s: &mut Surface, t: f64| {
        s.frame_at(veka::foundation::Instant::from_nanos((t * 1e9) as u64))
            .clone()
    };
    let mut s = Surface::new(effects(0));
    s.resize(Size::new(w as f32, h as f32), 1.0);
    let render = |list: &veka::graphics::DrawList| {
        render_to_rgba(
            &gpu,
            list,
            FrameInfo {
                width: w,
                height: h,
                scale: 1.0,
            },
        )
    };
    let rest = render(&at(&mut s, 10.0));
    s.set_root(effects(1));
    at(&mut s, 10.0);
    let mut moved = 0;
    for (i, t) in [0.0, 0.1, 0.2, 0.3, 0.45, 0.6, 0.8, 1.2, 2.0]
        .into_iter()
        .enumerate()
    {
        let img = render(&at(&mut s, 10.0 + t));
        if let Ok(dir) = std::env::var("VEKA_DUMP_DIR") {
            std::fs::write(format!("{dir}/effects-{i}.rgba"), &img).unwrap();
        }
        if img != rest {
            moved += 1;
        }
        if t >= 2.0 {
            assert!(img == rest, "still again at the end");
        }
    }
    assert!(moved >= 5, "{moved}");
}
