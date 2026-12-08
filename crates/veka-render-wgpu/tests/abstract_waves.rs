//! Abstract Waves (Veka Material System) against its reference, the Flow 6.0 prototype.
//!
//! `fixtures/abstract_waves/` holds the prototype's scene texture and two frames of its WebGL output
//! (panel closed, panel open with its slider), rendered by Chromium at 760 × 565. Veka draws the same
//! scene with the same surfaces, shapes and settings: the result must match.
//!
//! `VEKA_DUMP_DIR=dir` writes the images (`dir/*.rgba`, 760 × 565, or the given size).
//!
//! Without a GPU (nor a software one such as lavapipe or WARP), the tests stop without failing.

use veka_foundation::{Color, Rect};
use veka_graphics::{
    AbstractWavesMaterial, BackdropEffect, CornerRadii, DrawList, GlassShape, Image, MaterialEffect,
    MaterialKind, Shape,
};
use veka_render_wgpu::{FrameInfo, Gpu, render_to_rgba_with_stats};

const W: u32 = 760;
const H: u32 = 565;

fn gpu() -> Option<Gpu> {
    match Gpu::headless() {
        Ok(g) => Some(g),
        Err(e) => {
            eprintln!("no GPU, test skipped: {e:?}");
            None
        }
    }
}

fn frame(w: u32, h: u32) -> FrameInfo {
    FrameInfo {
        width: w,
        height: h,
        scale: 1.0,
    }
}

fn dump(name: &str, img: &[u8]) {
    if let Ok(dir) = std::env::var("VEKA_DUMP_DIR") {
        std::fs::write(format!("{dir}/{name}.rgba"), img).expect("write");
    }
}

fn fixture(name: &str) -> Image {
    let path = format!(
        "{}/tests/fixtures/abstract_waves/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    Image::decode(&std::fs::read(path).expect("fixture")).expect("png")
}

fn px(img: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * w + x) * 4) as usize;
    [img[i], img[i + 1], img[i + 2], img[i + 3]]
}

/// A surface of the prototype: rect, corner radius, chroma, intensity, opacity (`rects[i]`, `props[i]`).
struct Surface {
    rect: Rect,
    radius: f32,
    chroma: f32,
    intensity: f32,
    opacity: f32,
    lens: f32,
    /// Fused with the orb (the panel).
    orb: Option<Rect>,
}

fn waves(s: &Surface) -> (Shape, Rect, BackdropEffect) {
    let material = AbstractWavesMaterial {
        chroma: s.chroma,
        intensity: s.intensity,
        magnification: s.lens,
        ..AbstractWavesMaterial::default()
    };
    let mut effect = MaterialEffect::new(MaterialKind::AbstractWaves(material));
    let shape = Shape::RoundedRectangle(CornerRadii::all(s.radius));
    let mut bounds = s.rect;
    if let Some(orb) = s.orb {
        effect.shapes[0] = GlassShape { shape, rect: s.rect };
        effect.shapes[1] = GlassShape {
            shape: Shape::Circle,
            rect: orb,
        };
        effect.count = 2;
        effect.smoothness = 18.0;
        bounds = bounds.union(&orb);
    }
    (shape, bounds, BackdropEffect::Material(Box::new(effect)))
}

/// The prototype's frame: its scene, then its surfaces in its order.
fn prototype_frame(surfaces: &[Surface], clock: f32) -> DrawList {
    let mut l = DrawList::new();
    let scene = fixture("scene.png");
    l.image(
        &scene,
        Rect::new(0.0, 0.0, W as f32, H as f32),
        Rect::new(0.0, 0.0, 1.0, 1.0),
        1.0,
    );
    l.waves.time = clock;
    for s in surfaces {
        if s.opacity <= 0.01 {
            continue;
        }
        let (shape, rect, effect) = waves(s);
        if s.opacity < 1.0 {
            l.push(veka_graphics::DrawCommand::PushLayer { opacity: s.opacity });
        }
        l.backdrop(shape, rect, effect);
        if s.opacity < 1.0 {
            l.push(veka_graphics::DrawCommand::PopLayer);
        }
    }
    l
}

fn closed_surfaces() -> Vec<Surface> {
    vec![
        Surface {
            rect: Rect::new(9.0, 97.0, 121.0, 37.0),
            radius: 10.0,
            chroma: 1.0,
            intensity: 0.44,
            opacity: 1.0,
            lens: 0.0,
            orb: None,
        },
        Surface {
            rect: Rect::new(708.0, 12.5, 37.0, 37.0),
            radius: 15.0,
            chroma: 1.0,
            intensity: 0.83,
            opacity: 1.0,
            lens: 0.0,
            orb: None,
        },
        Surface {
            rect: Rect::new(348.5, 466.0, 172.0, 50.0),
            radius: 24.0,
            chroma: 1.0,
            intensity: 1.0,
            opacity: 1.0,
            lens: 0.0,
            orb: Some(Rect::new(530.5, 469.0, 44.0, 44.0)),
        },
    ]
}

fn open_surfaces() -> Vec<Surface> {
    vec![
        Surface {
            rect: Rect::new(9.0, 97.0, 121.0, 37.0),
            radius: 10.0,
            chroma: 1.0,
            intensity: 0.44,
            opacity: 1.0,
            lens: 0.0,
            orb: None,
        },
        Surface {
            rect: Rect::new(708.0, 12.5, 37.0, 37.0),
            radius: 15.0,
            chroma: 1.0,
            intensity: 0.83,
            opacity: 1.0,
            lens: 0.0,
            orb: None,
        },
        Surface {
            rect: Rect::new(298.5, 271.0, 272.0, 245.0),
            radius: 24.0,
            chroma: 1.0,
            intensity: 0.68,
            opacity: 1.0,
            lens: 0.0,
            orb: Some(Rect::new(558.5, 469.0, 44.0, 44.0)),
        },
        // The slider track, then its thumb (a lens): each refracts what is under it, panel included.
        Surface {
            rect: Rect::new(318.5, 391.0, 232.0, 9.0),
            radius: 5.0,
            chroma: 1.0,
            intensity: 0.45,
            opacity: 1.0,
            lens: 0.0,
            orb: None,
        },
        Surface {
            rect: Rect::new(445.797, 379.0, 38.0, 33.0),
            radius: 22.0,
            chroma: 1.0,
            intensity: 1.22,
            opacity: 1.0,
            lens: 1.0,
            orb: None,
        },
    ]
}

/// Mean absolute difference (0-255, RGB) between two images inside `area`, and the share of pixels that
/// differ by more than `tolerance` on a channel.
fn compare(a: &[u8], b: &[u8], area: Rect, tolerance: i32) -> (f32, f32) {
    let (mut sum, mut far, mut n) = (0i64, 0usize, 0usize);
    for y in area.y() as u32..area.max_y() as u32 {
        for x in area.x() as u32..area.max_x() as u32 {
            let (p, q) = (px(a, W, x, y), px(b, W, x, y));
            let d: Vec<i32> = (0..3).map(|i| (p[i] as i32 - q[i] as i32).abs()).collect();
            sum += d.iter().sum::<i32>() as i64;
            if d.iter().any(|&v| v > tolerance) {
                far += 1;
            }
            n += 1;
        }
    }
    (sum as f32 / (3 * n) as f32, far as f32 / n as f32)
}

fn check_against(name: &str, surfaces: &[Surface], clock: f32, areas: &[Rect]) {
    let Some(gpu) = gpu() else { return };
    let list = prototype_frame(surfaces, clock);
    let (img, stats) = render_to_rgba_with_stats(&gpu, &list, frame(W, H));
    dump(name, &img);
    let reference = fixture(&format!("prototype-{name}.png"));
    let reference = reference.pixels.to_vec();
    assert_eq!(
        stats.effects as usize,
        surfaces.iter().filter(|s| s.opacity > 0.01).count()
    );
    for area in areas {
        let (mean, far) = compare(&img, &reference, *area, 24);
        eprintln!("{name} {area:?}: mean {mean:.2}, beyond 24: {:.2} %", far * 100.0);
        assert!(mean < 3.0, "{name} {area:?}: mean difference {mean}");
        assert!(
            far < 0.03,
            "{name} {area:?}: {:.2} % of pixels differ",
            far * 100.0
        );
    }
}

#[test]
fn matches_the_prototype_closed() {
    let s = closed_surfaces();
    // Around the active navigation item, the bell, and the panel fused with its orb.
    check_against(
        "closed",
        &s,
        0.0996,
        &[
            Rect::new(0.0, 88.0, 140.0, 56.0),
            Rect::new(698.0, 2.0, 57.0, 57.0),
            Rect::new(338.0, 456.0, 246.0, 70.0),
        ],
    );
}

#[test]
fn matches_the_prototype_open() {
    let s = open_surfaces();
    // The open panel; the track and thumb (multilayer refraction) are inside it.
    check_against(
        "open",
        &s,
        1.6564,
        &[
            Rect::new(288.0, 261.0, 120.0, 120.0),
            Rect::new(288.0, 405.0, 330.0, 120.0),
            Rect::new(430.0, 370.0, 70.0, 50.0),
        ],
    );
}

#[test]
fn is_recognizable_on_a_uniform_background() {
    // The identity comes from the matter, not from a wallpaper: waves, rim and color on a flat color.
    let Some(gpu) = gpu() else { return };
    let (w, h) = (240, 120);
    for (bg, light) in [
        (Color::rgb(0.094, 0.098, 0.118), 0.0),
        (Color::rgb(0.914, 0.914, 0.933), 1.0),
    ] {
        let mut l = DrawList::new();
        l.fill(Shape::Rectangle, Rect::new(0.0, 0.0, w as f32, h as f32), bg);
        let material = AbstractWavesMaterial {
            light,
            ..AbstractWavesMaterial::default()
        };
        l.backdrop(
            Shape::RoundedRectangle(CornerRadii::all(24.0)),
            Rect::new(20.0, 20.0, 200.0, 80.0),
            BackdropEffect::Material(Box::new(MaterialEffect::new(MaterialKind::AbstractWaves(
                material,
            )))),
        );
        let img = render_to_rgba_with_stats(&gpu, &l, frame(w, h)).0;
        dump(
            if light > 0.5 {
                "uniform-light"
            } else {
                "uniform-dark"
            },
            &img,
        );
        let p = |x, y| px(&img, w, x, y);
        // Outside: the background, untouched.
        let out = p(5, 5);
        let bg8 = [bg.r, bg.g, bg.b].map(|c| (c * 255.0).round() as i32);
        assert!((0..3).all(|i| (out[i] as i32 - bg8[i]).abs() <= 1), "{out:?}");
        // Inside: not flat. Brightness varies along a vertical line (the waves) by several levels.
        let column: Vec<i32> = (30..90)
            .map(|y| p(120, y).iter().take(3).map(|&c| c as i32).sum())
            .collect();
        let (lo, hi) = (column.iter().min().unwrap(), column.iter().max().unwrap());
        assert!(hi - lo > 12, "{column:?}");
        // The rim, just inside the edge, is brighter than the middle.
        let rim: i32 = p(120, 22).iter().take(3).map(|&c| c as i32).sum();
        let mid: i32 = p(120, 60).iter().take(3).map(|&c| c as i32).sum();
        assert!(rim > mid, "rim {rim} mid {mid}");
        // Colored by the spectrum somewhere: red and blue apart from green.
        let colored = (25..215)
            .step_by(5)
            .flat_map(|x| (25..95).step_by(5).map(move |y| (x, y)))
            .any(|(x, y)| {
                let c = p(x, y);
                (c[0] as i32 - c[1] as i32).abs() > 6 || (c[2] as i32 - c[1] as i32).abs() > 6
            });
        assert!(colored);
    }
}

/// Mean chromatic spread (|r − g| + |b − g|) inside a 200 × 80 surface at (20, 20).
fn colorfulness(img: &[u8], w: u32) -> f32 {
    let mut sum = 0;
    let mut n = 0;
    for y in (25..95).step_by(3) {
        for x in (25..215).step_by(3) {
            let c = px(img, w, x, y);
            sum += (c[0] as i32 - c[1] as i32).abs() + (c[2] as i32 - c[1] as i32).abs();
            n += 1;
        }
    }
    sum as f32 / n as f32
}

#[test]
fn takes_its_color_with_focus_or_a_press() {
    // `chroma: .focus`: neutral at rest, colored once focused (eased) or while pressed.
    let Some(gpu) = gpu() else { return };
    let (w, h) = (240, 120);
    let render = |material: AbstractWavesMaterial, field: veka_graphics::WaveField| {
        let mut l = DrawList::new();
        l.fill(
            Shape::Rectangle,
            Rect::new(0.0, 0.0, w as f32, h as f32),
            Color::rgb(0.094, 0.098, 0.118),
        );
        l.backdrop(
            Shape::RoundedRectangle(CornerRadii::all(24.0)),
            Rect::new(20.0, 20.0, 200.0, 80.0),
            BackdropEffect::Material(Box::new(MaterialEffect::new(MaterialKind::AbstractWaves(
                material,
            )))),
        );
        l.waves = field;
        colorfulness(&render_to_rgba_with_stats(&gpu, &l, frame(w, h)).0, w)
    };
    let focus = |from, to, since| AbstractWavesMaterial {
        chroma: 0.0,
        focus: Some(veka_graphics::ChromaFocus { from, to, since }),
        ..AbstractWavesMaterial::default()
    };
    let at = |time| veka_graphics::WaveField {
        time,
        ..Default::default()
    };
    let always = render(AbstractWavesMaterial::default(), at(5.0));
    let rest = render(focus(0.0, 0.0, -100.0), at(5.0));
    let monochrome = render(
        AbstractWavesMaterial {
            chroma: 0.0,
            ..AbstractWavesMaterial::default()
        },
        at(5.0),
    );
    assert!(always > rest * 2.0 + 2.0, "always {always} rest {rest}");
    assert!(
        (rest - monochrome).abs() < 0.5,
        "rest {rest} monochrome {monochrome}"
    );
    // Focused at t = 5: halfway after ~0.09 s, colored after 1 s.
    let early = render(focus(0.0, 1.0, 5.0), at(5.02));
    let late = render(focus(0.0, 1.0, 5.0), at(6.0));
    assert!(
        early < late - 1.0 && late > always * 0.9,
        "{early} {late} {always}"
    );
    // A press inside the surface colors it; one outside does not.
    let pressed = |origin| veka_graphics::WaveField {
        time: 6.0,
        pulse_origin: origin,
        pulse_age: 1.0,
        ..Default::default()
    };
    let inside = render(
        focus(0.0, 0.0, -100.0),
        pressed(veka_foundation::Point::new(120.0, 60.0)),
    );
    let outside = render(
        focus(0.0, 0.0, -100.0),
        pressed(veka_foundation::Point::new(5.0, 5.0)),
    );
    assert!(inside > outside + 2.0, "inside {inside} outside {outside}");
    // `interactive: false` ignores the press.
    let still = render(
        AbstractWavesMaterial {
            interactive: false,
            ..focus(0.0, 0.0, -100.0)
        },
        pressed(veka_foundation::Point::new(120.0, 60.0)),
    );
    assert!((still - outside).abs() < 1.0, "still {still} outside {outside}");
}

#[test]
fn refracts_text_and_shapes() {
    // Stripes behind a surface: they are bent by the relief, not just blurred or tinted.
    let Some(gpu) = gpu() else { return };
    let (w, h) = (200, 100);
    let mut l = DrawList::new();
    l.fill(
        Shape::Rectangle,
        Rect::new(0.0, 0.0, w as f32, h as f32),
        Color::rgb(0.1, 0.1, 0.12),
    );
    for i in 0..25 {
        l.fill(
            Shape::Rectangle,
            Rect::new(i as f32 * 8.0, 0.0, 4.0, h as f32),
            Color::rgb(0.9, 0.9, 0.9),
        );
    }
    let plain = render_to_rgba_with_stats(&gpu, &l, frame(w, h)).0;
    l.backdrop(
        Shape::RoundedRectangle(CornerRadii::all(20.0)),
        Rect::new(20.0, 15.0, 160.0, 70.0),
        BackdropEffect::Material(Box::new(MaterialEffect::new(MaterialKind::AbstractWaves(
            AbstractWavesMaterial::default(),
        )))),
    );
    let img = render_to_rgba_with_stats(&gpu, &l, frame(w, h)).0;
    dump("stripes", &img);
    // Inside, the sharp stripes are still visible (no blur)…
    let row: Vec<u8> = (60..140).map(|x| px(&img, w, x, 50)[1]).collect();
    assert!(
        row.iter().max().unwrap() - row.iter().min().unwrap() > 80,
        "{row:?}"
    );
    // …but displaced: along the row, many pixels differ strongly from the flat image.
    let moved = (25..175)
        .filter(|&x| (px(&img, w, x, 50)[1] as i32 - px(&plain, w, x, 50)[1] as i32).abs() > 100)
        .count();
    assert!(moved > 10, "{moved}");
}

#[test]
fn glass_is_unchanged_by_the_materials() {
    // The glass and a material in the same list: the glass's pixels are those of a list without the
    // material (no regression of the existing glass).
    let Some(gpu) = gpu() else { return };
    let (w, h) = (240, 100);
    let base = |l: &mut DrawList| {
        for i in 0..30 {
            l.fill(
                Shape::Rectangle,
                Rect::new(i as f32 * 8.0, 0.0, 4.0, h as f32),
                if i % 2 == 0 {
                    Color::rgb(0.9, 0.3, 0.2)
                } else {
                    Color::rgb(0.1, 0.4, 0.9)
                },
            );
        }
        l.backdrop(
            Shape::Capsule,
            Rect::new(10.0, 20.0, 100.0, 50.0),
            BackdropEffect::Glass(Box::default()),
        );
    };
    let mut a = DrawList::new();
    base(&mut a);
    let mut b = DrawList::new();
    base(&mut b);
    b.backdrop(
        Shape::RoundedRectangle(CornerRadii::all(20.0)),
        Rect::new(150.0, 20.0, 80.0, 60.0),
        BackdropEffect::Material(Box::new(MaterialEffect::new(MaterialKind::AbstractWaves(
            AbstractWavesMaterial::default(),
        )))),
    );
    let ia = render_to_rgba_with_stats(&gpu, &a, frame(w, h)).0;
    let ib = render_to_rgba_with_stats(&gpu, &b, frame(w, h)).0;
    for y in 0..h {
        for x in 0..120 {
            assert_eq!(px(&ia, w, x, y), px(&ib, w, x, y), "({x}, {y})");
        }
    }
}

#[test]
fn the_vk_demo_renders() {
    // `examples/vk/abstract_waves.vk`, the comparison demo, closed then open (slider over the panel).
    let Some(gpu) = gpu() else { return };
    use veka::prelude::*;
    let src = include_str!("../../veka/examples/vk/abstract_waves.vk");
    let program = veka::lang::Program::new(src);
    assert!(program.errors().is_empty());
    let mut s = veka::ui::Surface::new(program.view("AbstractWaves"));
    s.resize(Size::new(760.0, 565.0), 2.0);
    let list = s.frame().clone();
    let frame = FrameInfo {
        scale: 2.0,
        ..frame(1520, 1130)
    };
    let (img, stats) = render_to_rgba_with_stats(&gpu, &list, frame);
    dump("demo", &img);
    assert_eq!(stats.effects, 3, "{stats:?}");
    // Open the panel: it grows, and its slider's track and thumb are drawn over the matter.
    let p = Point::new(420.0, 491.0);
    s.handle(veka::ui::InputEvent::PointerDown {
        position: p,
        button: veka::ui::PointerButton::Primary,
    });
    s.handle(veka::ui::InputEvent::PointerUp {
        position: p,
        button: veka::ui::PointerButton::Primary,
    });
    for k in 1..=60 {
        s.frame_at(veka_foundation::Instant::from_nanos(k * 1_000_000_000 / 60));
    }
    let list = s.frame().clone();
    let img = render_to_rgba_with_stats(&gpu, &list, frame).0;
    dump("demo-open", &img);
    assert!(
        s.texts().iter().any(|t| t.starts_with("Amplitude")),
        "{:?}",
        s.texts()
    );
}
