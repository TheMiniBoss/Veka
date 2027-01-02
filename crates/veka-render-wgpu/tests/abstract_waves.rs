//! Abstract Waves (Veka Material System) against its reference, the Flow 6.0 prototype.
//!
//! `fixtures/abstract_waves/` holds the prototype's scene texture and two frames of its WebGL output
//! (panel closed, panel open with its slider), rendered by Chromium at 760 × 565. Veka draws the same
//! scene with the same surfaces, shapes and settings: the result must match. The tests use the prototype's settings (`AbstractWavesMaterial::v6()`), not Veka's
//! defaults.
//!
//! `VEKA_DUMP_DIR=dir` writes the images (`dir/*.rgba`, 760 × 565, or the given size).
//!
//! Without a GPU (nor a software one such as lavapipe or WARP), the tests stop without failing.

mod glass;

use veka_foundation::{Color, Rect};
use veka_graphics::{
    AbstractWavesMaterial, BackdropEffect, CornerRadii, DrawList, Image, MaterialEffect, MaterialKind, Shape,
    SurfaceShape,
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
        ..AbstractWavesMaterial::v6()
    };
    let mut effect = MaterialEffect::new(MaterialKind::AbstractWaves(material));
    let shape = Shape::RoundedRectangle(CornerRadii::all(s.radius));
    let mut bounds = s.rect;
    if let Some(orb) = s.orb {
        effect.shapes[0] = SurfaceShape { shape, rect: s.rect };
        effect.shapes[1] = SurfaceShape {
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
            ..AbstractWavesMaterial::v6()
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
        ..AbstractWavesMaterial::v6()
    };
    let at = |time| veka_graphics::WaveField {
        time,
        ..Default::default()
    };
    let always = render(AbstractWavesMaterial::v6(), at(5.0));
    let rest = render(focus(0.0, 0.0, -100.0), at(5.0));
    let monochrome = render(
        AbstractWavesMaterial {
            chroma: 0.0,
            ..AbstractWavesMaterial::v6()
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

/// A flat background: what changes is the matter itself (waves, rim, color), not a refracted pattern.
fn flat(l: &mut DrawList, w: u32, h: u32) {
    l.fill(
        Shape::Rectangle,
        Rect::new(0.0, 0.0, w as f32, h as f32),
        Color::rgb(0.32, 0.33, 0.36),
    );
}

/// A striped background (so refraction shows), `w` × `h`.
fn stripes(l: &mut DrawList, w: u32, h: u32) {
    l.fill(
        Shape::Rectangle,
        Rect::new(0.0, 0.0, w as f32, h as f32),
        Color::rgb(0.1, 0.1, 0.12),
    );
    for i in 0..(w / 8) {
        l.fill(
            Shape::Rectangle,
            Rect::new(i as f32 * 8.0, 0.0, 3.0, h as f32),
            Color::rgb(0.8, 0.8, 0.85),
        );
    }
}

fn surface(rects: &[Rect], smoothness: f32) -> (Shape, Rect, BackdropEffect) {
    let shape = Shape::RoundedRectangle(CornerRadii::all(20.0));
    let mut effect = MaterialEffect::new(MaterialKind::AbstractWaves(AbstractWavesMaterial::v6()));
    let mut bounds = rects[0];
    if rects.len() > 1 {
        for (k, r) in rects.iter().enumerate() {
            effect.shapes[k] = SurfaceShape { shape, rect: *r };
            bounds = bounds.union(r);
        }
        effect.count = rects.len() as u8;
        effect.smoothness = smoothness;
    }
    (shape, bounds, BackdropEffect::Material(Box::new(effect)))
}

/// Largest difference of one channel between two images along row `y`, from `x0` to `x1`.
fn row_diff(a: &[u8], b: &[u8], w: u32, y: u32, x0: u32, x1: u32) -> i32 {
    (x0..x1)
        .flat_map(|x| {
            let (p, q) = (px(a, w, x, y), px(b, w, x, y));
            (0..3).map(move |i| (p[i] as i32 - q[i] as i32).abs())
        })
        .max()
        .unwrap()
}

#[test]
fn fused_surfaces_have_no_inner_edge() {
    // Two overlapping surfaces of a group read as one: across the old edges, the same matter as a single
    // surface covering both (no rim, no seam). Drawn apart (no group), the upper one shows its rim over
    // the other. On a flat background: refraction moves nothing, the matter alone is compared.
    let Some(gpu) = gpu() else { return };
    let (w, h) = (240, 120);
    let a = Rect::new(20.0, 20.0, 110.0, 80.0);
    let b = Rect::new(100.0, 20.0, 120.0, 80.0);
    let draw = |parts: &[(Shape, Rect, BackdropEffect)]| {
        let mut l = DrawList::new();
        flat(&mut l, w, h);
        l.waves.time = 1.5;
        for (shape, rect, effect) in parts {
            l.backdrop(*shape, *rect, effect.clone());
        }
        render_to_rgba_with_stats(&gpu, &l, frame(w, h)).0
    };
    let single = draw(&[surface(&[Rect::new(20.0, 20.0, 200.0, 80.0)], 0.0)]);
    let fused = draw(&[surface(&[a, b], 18.0)]);
    let apart = draw(&[surface(&[a], 0.0), surface(&[b], 0.0)]);
    dump("fused", &fused);
    dump("apart", &apart);
    // Rows across both old edges (x = 100 and x = 130), away from the outer rims.
    let (mut fused_diff, mut apart_diff) = (0, 0);
    for y in (35..86).step_by(5) {
        fused_diff = fused_diff.max(row_diff(&fused, &single, w, y, 90, 140));
        apart_diff = apart_diff.max(row_diff(&apart, &single, w, y, 90, 140));
    }
    assert!(fused_diff <= 6, "fused {fused_diff}");
    assert!(
        apart_diff > fused_diff * 3 + 10,
        "apart {apart_diff} fused {fused_diff}"
    );
}

#[test]
fn the_field_stays_continuous_while_a_surface_moves() {
    // The field lives in window points: a surface moved, resized or morphing shows the waves of the
    // window under it, not its own copy carried along. The middle of two different rectangles that both
    // cover a point shows the same matter there.
    let Some(gpu) = gpu() else { return };
    let (w, h) = (240, 160);
    let draw = |r: Rect| {
        let mut l = DrawList::new();
        flat(&mut l, w, h);
        l.waves.time = 2.0;
        let (shape, rect, effect) = surface(&[r], 0.0);
        l.backdrop(shape, rect, effect);
        render_to_rgba_with_stats(&gpu, &l, frame(w, h)).0
    };
    let from = draw(Rect::new(20.0, 20.0, 160.0, 100.0));
    let to = draw(Rect::new(50.0, 40.0, 170.0, 110.0));
    // Deep inside both (far from both rims): same pixels.
    let mut worst = 0;
    for y in (75..100).step_by(2) {
        worst = worst.max(row_diff(&from, &to, w, y, 100, 150));
    }
    assert!(worst <= 6, "{worst}");
}

#[test]
fn a_surface_refracts_the_surface_behind_it() {
    // Multilayer: a small surface over a larger one bends the matter of the larger one (the engine
    // recaptures the composed area), without any slider-specific code.
    let Some(gpu) = gpu() else { return };
    let (w, h) = (240, 120);
    let thumb = Rect::new(100.0, 45.0, 44.0, 30.0);
    let draw = |with_thumb: bool, with_panel: bool| {
        let mut l = DrawList::new();
        stripes(&mut l, w, h);
        l.waves.time = 1.0;
        if with_panel {
            let (shape, rect, effect) = surface(&[Rect::new(20.0, 20.0, 200.0, 80.0)], 0.0);
            l.backdrop(shape, rect, effect);
        }
        if with_thumb {
            let material = AbstractWavesMaterial {
                magnification: 1.0,
                intensity: 0.6,
                ..AbstractWavesMaterial::v6()
            };
            l.backdrop(
                Shape::Capsule,
                thumb,
                BackdropEffect::Material(Box::new(MaterialEffect::new(MaterialKind::AbstractWaves(
                    material,
                )))),
            );
        }
        let (img, stats) = render_to_rgba_with_stats(&gpu, &l, frame(w, h));
        (img, stats)
    };
    let (panel, _) = draw(false, true);
    let (both, stats) = draw(true, true);
    let (thumb_only, _) = draw(true, false);
    dump("layers", &both);
    assert_eq!(stats.effects, 2, "{stats:?}");
    // Under the thumb the image changes, and differs from the thumb over the bare background: what it
    // bends is the panel's matter.
    let changed = row_diff(&both, &panel, w, 60, 106, 138);
    let not_bare = row_diff(&both, &thumb_only, w, 60, 106, 138);
    assert!(changed > 20 && not_bare > 20, "{changed} {not_bare}");
    // Outside the thumb, the panel is untouched.
    assert!(row_diff(&both, &panel, w, 60, 30, 90) <= 1);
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
            AbstractWavesMaterial::v6(),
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
            glass::drawn(glass::Glass::CLEAR, Vec::new()),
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
            AbstractWavesMaterial::v6(),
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
    // `examples/vk/abstract_waves.vk`, the comparison demo: closed, open (the slider's track and thumb
    // drawn over the panel), the thumb dragged, the panel detached from its orb, a row's menu.
    let Some(gpu) = gpu() else { return };
    use veka::prelude::*;
    use veka::ui::{InputEvent, PointerButton};
    let src = include_str!("../../veka/examples/vk/abstract_waves.vk");
    let program = veka::lang::Program::new(src);
    assert!(program.errors().is_empty());
    let mut s = veka::ui::Surface::new(program.view("AbstractWaves"));
    s.resize(Size::new(760.0, 565.0), 2.0);
    let frame = FrameInfo {
        scale: 2.0,
        ..frame(1520, 1130)
    };
    let mut tick = 0u64;
    let mut settle = |s: &mut veka::ui::Surface| {
        for _ in 0..60 {
            tick += 1;
            s.frame_at(veka_foundation::Instant::from_nanos(tick * 1_000_000_000 / 60));
        }
    };
    let render = |s: &mut veka::ui::Surface, name: &str| {
        let list = s.frame().clone();
        let (img, stats) = render_to_rgba_with_stats(&gpu, &list, frame);
        dump(name, &img);
        (img, stats.effects)
    };
    let down = |s: &mut veka::ui::Surface, p: Point| {
        s.handle(InputEvent::PointerDown {
            position: p,
            button: PointerButton::Primary,
        })
    };
    let up = |s: &mut veka::ui::Surface, p: Point| {
        s.handle(InputEvent::PointerUp {
            position: p,
            button: PointerButton::Primary,
        })
    };
    let tap = |s: &mut veka::ui::Surface, p: Point| {
        down(s, p);
        up(s, p);
    };
    settle(&mut s);
    assert_eq!(render(&mut s, "demo").1, 3);
    // Open the panel: the slider's track and thumb are surfaces of their own, over the panel's matter.
    tap(&mut s, Point::new(420.0, 491.0));
    settle(&mut s);
    assert!(
        s.texts().iter().any(|t| t.starts_with("Amplitude")),
        "{:?}",
        s.texts()
    );
    assert_eq!(render(&mut s, "demo-open").1, 5);
    let thumb = |s: &veka::ui::Surface| {
        let r = s.rects_of("material");
        r.iter()
            .copied()
            .find(|r| {
                r.height() > 32.0
                    && r.height() < 42.0
                    && r.width() > 36.0
                    && r.width() < 60.0
                    && r.origin.y > 300.0
            })
            .expect("thumb")
    };
    // Drag along the slider (its layout centre is the track's middle): the thumb swells while held and
    // the amplitude follows the pointer.
    let c = thumb(&s).center();
    down(&mut s, c);
    s.handle(InputEvent::PointerMoved {
        position: Point::new(c.x - 60.0, c.y),
    });
    settle(&mut s);
    assert!(thumb(&s).width() > 50.0, "{:?}", thumb(&s));
    assert!(s.texts().iter().any(|t| t == "Amplitude 24%"), "{:?}", s.texts());
    render(&mut s, "demo-drag");
    up(&mut s, Point::new(c.x - 60.0, c.y));
    settle(&mut s);
    assert!(thumb(&s).width() < 40.0);
    // The orb detaches the panel: the group's panel shape rises away from the orb (offsets included).
    let panel = |s: &mut veka::ui::Surface| {
        s.frame()
            .commands
            .iter()
            .find_map(|c| match c {
                veka_graphics::DrawCommand::Backdrop {
                    effect: BackdropEffect::Material(m),
                    ..
                } if m.count == 2 => Some(m.shapes[0].rect),
                _ => None,
            })
            .expect("panel and orb")
    };
    let before = panel(&mut s);
    let orb = s
        .rects_of("material")
        .into_iter()
        .find(|r| (r.width() - 44.0).abs() < 0.5 && (r.height() - 44.0).abs() < 0.5)
        .expect("orb");
    tap(&mut s, orb.center());
    settle(&mut s);
    let after = panel(&mut s);
    assert!(after.origin.y < before.origin.y - 60.0, "{before:?} {after:?}");
    render(&mut s, "demo-detached");
    // The "···" of the first row grows into its menu.
    tap(&mut s, orb.center());
    settle(&mut s);
    let more = s
        .rects_of("material")
        .into_iter()
        .find(|r| (r.width() - 34.0).abs() < 0.5 && r.origin.y < 300.0)
        .expect("row button");
    tap(&mut s, more.center());
    settle(&mut s);
    assert!(s.texts().iter().any(|t| t == "Rename"), "{:?}", s.texts());
    let (_, effects) = render(&mut s, "demo-menu");
    assert_eq!(effects, 6);
}

#[test]
fn a_hundred_surfaces_stay_bounded() {
    // Load test. Surfaces further apart than their reach (what their refraction and reflection read
    // around them) share one capture of the background. Closer ones recapture what the previous one
    // composed, so that each refracts its neighbours: at most one capture (a copy, no blur pyramid) and
    // two passes per surface. Drawing the frame twice gives the same image: no state is kept.
    let Some(gpu) = gpu() else { return };
    let grid = |n: u32, step: f32, size: u32| {
        let mut l = DrawList::new();
        stripes(&mut l, size, size);
        l.waves.time = 3.0;
        for i in 0..n * n {
            let (x, y) = ((i % n) as f32 * step + 5.0, (i / n) as f32 * step + 5.0);
            let (shape, rect, effect) = surface(&[Rect::new(x, y, 40.0, 40.0)], 0.0);
            l.backdrop(shape, rect, effect);
        }
        l
    };
    let sparse = grid(3, 170.0, 500);
    let (_, stats) = render_to_rgba_with_stats(&gpu, &sparse, frame(500, 500));
    assert_eq!((stats.effects, stats.captures), (9, 1), "{stats:?}");

    let dense = grid(10, 50.0, 500);
    let start = std::time::Instant::now();
    let (a, stats) = render_to_rgba_with_stats(&gpu, &dense, frame(500, 500));
    eprintln!("100 surfaces: {stats:?} in {:?}", start.elapsed());
    assert_eq!(stats.effects, 100, "{stats:?}");
    assert!(stats.captures <= 100, "{stats:?}");
    assert!(stats.passes <= 2 * 100 + 4, "{stats:?}");
    let (b, _) = render_to_rgba_with_stats(&gpu, &dense, frame(500, 500));
    assert!(a == b);
}

#[test]
fn every_tuning_value_reaches_the_shader() {
    // Each finer constant (the Flow studio's) changes the image; the defaults give the prototype (see the
    // fidelity tests above).
    let Some(gpu) = gpu() else { return };
    let (w, h) = (240, 120);
    let render = |tuning: veka_graphics::WavesTuning| {
        let mut l = DrawList::new();
        stripes(&mut l, w, h);
        l.waves = veka_graphics::WaveField {
            time: 2.0,
            pressure: 1.0,
            pulse_origin: veka_foundation::Point::new(90.0, 60.0),
            pulse_age: 0.2,
            ..Default::default()
        };
        l.pointer = Some(veka_foundation::Point::new(150.0, 60.0));
        let material = AbstractWavesMaterial {
            magnification: 1.0,
            tuning,
            ..AbstractWavesMaterial::v6()
        };
        l.backdrop(
            Shape::RoundedRectangle(CornerRadii::all(24.0)),
            Rect::new(20.0, 20.0, 200.0, 80.0),
            BackdropEffect::Material(Box::new(MaterialEffect::new(MaterialKind::AbstractWaves(
                material,
            )))),
        );
        render_to_rgba_with_stats(&gpu, &l, frame(w, h)).0
    };
    let base = render(veka_graphics::WavesTuning::V6);
    type Set = fn(&mut veka_graphics::WavesTuning);
    let changes: [(&str, Set); 25] = [
        ("frequency", |t| t.frequency = 1.6),
        ("bend", |t| t.bend = 2.5),
        ("fold_height", |t| t.fold_height = 4.0),
        ("fiber_height", |t| t.fiber_height = 0.8),
        ("fiber_frequency", |t| t.fiber_frequency = 7.0),
        ("bezel_height", |t| t.bezel_height = 9.0),
        ("bezel_width", |t| t.bezel_width = 14.0),
        ("pressure", |t| t.pressure = 3.0),
        ("pulse", |t| t.pulse = 3.0),
        ("pulse_speed", |t| t.pulse_speed = 60.0),
        ("pulse_width", |t| t.pulse_width = 10.0),
        ("pulse_decay", |t| t.pulse_decay = 8.0),
        ("reflection", |t| t.reflection = 0.0),
        ("reflection_offset", |t| t.reflection_offset = 60.0),
        ("shininess", |t| t.shininess = 4.0),
        ("specular", |t| t.specular = 3.0),
        ("rim", |t| t.rim = 3.0),
        ("shadow", |t| t.shadow = 0.8),
        ("tint", |t| t.tint = 4.0),
        ("veil", |t| t.veil = 0.5),
        ("clarity", |t| t.clarity = 1.0),
        ("lens", |t| t.lens = 3.0),
        ("edge_refraction", |t| t.edge_refraction = 9.0),
        ("fold_light", |t| t.fold_light = 1.0),
        ("edge_light", |t| t.edge_light = 1.0),
    ];
    for (name, set) in changes {
        let mut t = veka_graphics::WavesTuning::V6;
        set(&mut t);
        let img = render(t);
        let differ = img.chunks(4).zip(base.chunks(4)).filter(|(a, b)| a != b).count();
        assert!(differ > 50, "{name}: {differ} pixels changed");
    }
}

/// How many pixels of an opaque surface of `size` show the red that is only around it.
fn red_inside(gpu: &Gpu, size: (f32, f32), edge_refraction: f32) -> usize {
    let (w, h) = (300u32, 200u32);
    let mut l = DrawList::new();
    l.fill(
        Shape::Rectangle,
        Rect::new(0.0, 0.0, w as f32, h as f32),
        Color::rgb(1.0, 0.0, 0.0),
    );
    let rect = Rect::new(150.0 - size.0 / 2.0, 100.0 - size.1 / 2.0, size.0, size.1);
    let shape = Shape::RoundedRectangle(CornerRadii::all(14.0));
    l.fill(shape, rect, Color::rgb(0.0, 0.0, 1.0));
    let mut material = AbstractWavesMaterial {
        chroma: 0.0,
        ..AbstractWavesMaterial::default()
    };
    material.tuning.edge_refraction = edge_refraction;
    // The bezel and the waves alone would bend nothing here.
    material.refraction = 0.0;
    l.backdrop(
        shape,
        rect,
        BackdropEffect::Material(Box::new(MaterialEffect::new(MaterialKind::AbstractWaves(
            material,
        )))),
    );
    let img = render_to_rgba_with_stats(gpu, &l, frame(w, h)).0;
    let inside = rect.inset(veka_foundation::Insets::all(2.0));
    let mut n = 0;
    for y in inside.y() as u32..inside.max_y() as u32 {
        for x in (inside.x() + 14.0) as u32..(inside.max_x() - 14.0) as u32 {
            let [r, _, b, _] = px(&img, w, x, y);
            n += usize::from(r > b);
        }
    }
    n
}

#[test]
fn the_edge_brings_in_what_is_outside_a_large_surface_only() {
    let Some(gpu) = gpu() else { return };
    // Even an opaque panel refracts at its edge.
    let edge = AbstractWavesMaterial::default().tuning.edge_refraction;
    assert!(edge > 0.0);
    assert!(red_inside(&gpu, (200.0, 120.0), edge) > 200);
    assert_eq!(red_inside(&gpu, (200.0, 120.0), 0.0), 0);
    // A button keeps its color up to its rim.
    assert_eq!(red_inside(&gpu, (90.0, 32.0), edge), 0);
}

/// Without color, on a window of one gray: how much each row of the left edge gains with the edge light.
fn side_gain(gpu: &Gpu, gray: f32, light: bool) -> Vec<(i32, i32)> {
    let (w, h) = (240u32, 200u32);
    let rect = Rect::new(20.0, 20.0, 200.0, 160.0);
    let shape = Shape::RoundedRectangle(CornerRadii::all(24.0));
    let render = |edge_light: f32| {
        let mut l = DrawList::new();
        l.fill(
            Shape::Rectangle,
            Rect::new(0.0, 0.0, w as f32, h as f32),
            Color::rgb(gray, gray, gray),
        );
        let mut material = AbstractWavesMaterial {
            chroma: 0.0,
            light: f32::from(u8::from(light)),
            ..AbstractWavesMaterial::default()
        };
        material.tuning.edge_light = edge_light;
        // The rim of the folds gives way to the light: left out, only the light differs.
        material.tuning.fold_light = 0.0;
        let kind = MaterialKind::AbstractWaves(material);
        l.backdrop(
            shape,
            rect,
            BackdropEffect::Material(Box::new(MaterialEffect::new(kind))),
        );
        render_to_rgba_with_stats(gpu, &l, frame(w, h)).0
    };
    let (without, with) = (render(0.0), render(1.0));
    (50..150)
        .map(|y| {
            let gains =
                (20..26).map(|x| i32::from(px(&with, w, x, y)[1]) - i32::from(px(&without, w, x, y)[1]));
            (gains.clone().min().unwrap(), gains.max().unwrap())
        })
        .collect()
}

#[test]
fn the_edge_light_is_whole_along_the_sides_in_light_and_dark() {
    let Some(gpu) = gpu() else { return };
    // Dark: a light line on every row. Light, where white does not show: a darker hairline on every row.
    let dark = side_gain(&gpu, 0.11, false);
    assert!(dark.iter().all(|(_, up)| *up >= 8), "{dark:?}");
    let light = side_gain(&gpu, 0.95, true);
    assert!(light.iter().all(|(down, _)| *down <= -30), "{light:?}");
}
