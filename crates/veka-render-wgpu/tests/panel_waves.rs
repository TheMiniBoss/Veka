//! Text on a still panel of matter ([`Material::panel`]): its waves stay visible, and quiet enough to read
//! small secondary text over them. With `VEKA_DUMP_DIR`, writes `panel-waves-<scheme>.rgba` (460 × 840).
//!
//! Without a GPU (not even a software one like lavapipe or WARP), the test stops without failing.

use veka::prelude::*;
use veka::ui::views::Material;
use veka::ui::{InputEvent, PointerButton};
use veka_render_wgpu::{FrameInfo, Gpu, render_to_rgba};

const W: u32 = 230;
const H: u32 = 420;

fn draw(gpu: &Gpu, scheme: ColorScheme, content: fn() -> Element) -> Vec<u8> {
    let mut s = Surface::new(component(move || {
        content()
            .padding(16)
            .frame(210, 400)
            .material(Material::panel())
            .frame(W as f32, H as f32)
            .background(Token::WindowBackground)
    }));
    s.set_system_appearance(scheme, None);
    s.resize(Size::new(W as f32, H as f32), 2.0);
    s.frame();
    let list = s.frame().clone();
    let frame = FrameInfo {
        width: W * 2,
        height: H * 2,
        scale: 2.0,
    };
    render_to_rgba(gpu, &list, frame)
}

fn labels() -> Element {
    let quiet = || Token::Foreground.secondary();
    VStack![alignment: Alignment::Leading, spacing: 8;
        TextField("Search in the project", State::new(String::new())),
        Text("App.vk"),
        Text("DirectionalLight"),
        Text("Data").font(Font::Caption).foreground(quiet()),
        Text("No values yet. A value is what the screen remembers.").font(Font::Caption).foreground(quiet()),
    ]
}

#[test]
fn small_text_reads_over_the_waves_of_a_panel() {
    let gpu = match Gpu::headless() {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("no GPU, test skipped: {e:?}");
            return;
        }
    };
    for (scheme, name) in [(ColorScheme::Light, "light"), (ColorScheme::Dark, "dark")] {
        if let Ok(dir) = std::env::var("VEKA_DUMP_DIR") {
            let img = draw(&gpu, scheme, labels);
            std::fs::write(format!("{dir}/panel-waves-{name}.rgba"), img).unwrap();
        }
        // The matter alone, away from its rim.
        let img = draw(&gpu, scheme, || Spacer().into_element());
        let mut gray = Vec::new();
        for y in 60..(H * 2 - 60) {
            for x in 60..(W * 2 - 60) {
                let i = ((y * W * 2 + x) * 4) as usize;
                gray.push(0.2126 * img[i] as f32 + 0.7152 * img[i + 1] as f32 + 0.0722 * img[i + 2] as f32);
            }
        }
        gray.sort_by(f32::total_cmp);
        let at = |share: f32| gray[(share * (gray.len() - 1) as f32) as usize];
        let (low, high) = (at(0.02), at(0.98));
        let spread = high - low;
        // White folds show less on a light window: they are higher there.
        let (least, most) = if scheme == ColorScheme::Light {
            (4.0, 9.0)
        } else {
            (2.0, 7.0)
        };
        assert!(
            spread >= least,
            "{name}: the waves of a panel are gone ({low} to {high})"
        );
        assert!(
            spread <= most,
            "{name}: the waves of a panel are too strong ({low} to {high})"
        );
    }
}

/// What lies over other content is clear: whatever passes under it, its text keeps its contrast.
#[test]
fn text_reads_on_a_floating_panel_over_any_content() {
    let gpu = match Gpu::headless() {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("no GPU, test skipped: {e:?}");
            return;
        }
    };
    let luminance = |c: &[u8]| {
        let l = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * l(c[0]) + 0.7152 * l(c[1]) + 0.0722 * l(c[2])
    };
    for (scheme, text) in [(ColorScheme::Light, 0.0), (ColorScheme::Dark, 1.0)] {
        for behind in [
            Color::White,
            Color::Black,
            Color::hex(0xF5A533),
            Color::hex(0x0A50C8),
        ] {
            let mut s = Surface::new(component(move || {
                Panel::new(vec![Spacer().frame(170, 360)])
                    .floating(true)
                    .into_element()
                    .frame(190, 380)
                    .frame(W as f32, H as f32)
                    .background(behind)
            }));
            s.set_system_appearance(scheme, None);
            s.resize(Size::new(W as f32, H as f32), 2.0);
            s.frame();
            let list = s.frame().clone();
            let frame = FrameInfo {
                width: W * 2,
                height: H * 2,
                scale: 2.0,
            };
            let img = render_to_rgba(&gpu, &list, frame);
            for y in (200..700).step_by(10) {
                for x in (80..380).step_by(10) {
                    let l = luminance(&img[((y * W * 2 + x) * 4) as usize..]);
                    let contrast = (f32::max(l, text) + 0.05) / (f32::min(l, text) + 0.05);
                    assert!(
                        contrast >= 4.5,
                        "{scheme:?} over {behind:?}: {contrast} at {x}, {y}"
                    );
                }
            }
        }
    }
}

/// Seen on a real Mac: the labels behind an alert read through its message. What shows through is blurred enough to be
/// a stain of color, never letters: no sharp step between two points side by side.
#[test]
fn no_letters_show_through_an_alert() {
    let gpu = match Gpu::headless() {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("no GPU, test skipped: {e:?}");
            return;
        }
    };
    let (w, h) = (400, 300);
    let render = |scheme, behind: &'static str| {
        let mut s = Surface::new(component(move || {
            let line = || Text(behind).font(Font::Headline);
            VStack![spacing: 4; line(), line(), line(), line(), line(), line(), line(), line(), line(), line()]
                .frame(w as f32, h as f32)
                .background(Token::WindowBackground)
                .alert("Saved", State::new(true), vec![], Some("Your file is safe."))
        }));
        s.set_system_appearance(scheme, None);
        s.resize(Size::new(w as f32, h as f32), 2.0);
        for i in 1..120 {
            s.frame_at(veka::foundation::Instant::from_nanos(i * 16_666_667));
        }
        let frame = FrameInfo {
            width: w * 2,
            height: h * 2,
            scale: 2.0,
        };
        render_to_rgba(&gpu, s.draw_list(), frame)
    };
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let (with, without) = (render(scheme, "Letters behind the alert"), render(scheme, " "));
        let shows = |x: u32, y: u32| {
            let i = ((y * w * 2 + x) * 4 + 1) as usize;
            i32::from(with[i]) - i32::from(without[i])
        };
        // On both sides of the alert's own text, over the lines behind.
        let step = (180..420)
            .flat_map(|y| (240..290).chain(510..560).map(move |x| (x, y)))
            .map(|(x, y)| (shows(x, y) - shows(x + 2, y)).abs())
            .max()
            .unwrap();
        assert!(step <= 8, "{scheme:?}: {step}");
    }
}

/// Seen on a Mac with an ordinary screen: at one pixel per point the blur of menus rounded down to none, and the letters
/// behind mixed with those of the menu. Lines of text behind a floating panel leave no strokes, at both scales.
#[test]
fn no_letters_show_through_a_floating_panel() {
    let gpu = match Gpu::headless() {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("no GPU, test skipped: {e:?}");
            return;
        }
    };
    let (w, h) = (320, 240);
    for scale in [1u32, 2] {
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            let mut s = Surface::new(component(move || {
                let line = || Text("PQRSTUVWXYZ 0123456789 view PQRSTUVWXYZ");
                ZStack![
                    VStack![spacing: 4; line(), line(), line(), line(), line(), line(), line(), line(), line(), line()],
                    Panel::new(vec![Spacer().frame(200, 130)]).floating(true).into_element(),
                ]
                .frame(w as f32, h as f32)
                .background(Token::WindowBackground)
            }));
            s.set_system_appearance(scheme, None);
            s.resize(Size::new(w as f32, h as f32), scale as f32);
            s.frame();
            let list = s.frame().clone();
            let frame = FrameInfo {
                width: w * scale,
                height: h * scale,
                scale: scale as f32,
            };
            let img = render_to_rgba(&gpu, &list, frame);
            let at = |x: u32, y: u32| i32::from(img[((y * w * scale + x) * 4 + 1) as usize]);
            // How much a point differs from those beside it, two points away: the strokes of letters are that thin.
            let reach = 2 * scale;
            let (mut sum, mut n) = (0, 0);
            for y in 70 * scale..170 * scale {
                for x in 80 * scale..240 * scale {
                    sum += (2 * at(x, y) - at(x - reach, y) - at(x + reach, y)).abs();
                    n += 1;
                }
            }
            let strokes = sum as f32 / n as f32;
            // Light text on dark steps more than dark text on light.
            let most = if scheme == ColorScheme::Light { 4.5 } else { 8.5 };
            assert!(strokes <= most, "{scheme:?} at scale {scale}: {strokes}");
        }
    }
}

/// The label of a secondary button and the text of a field take the color of the theme's text, whatever picture they
/// lie on.
#[test]
fn buttons_and_fields_read_on_the_opposite_of_their_theme() {
    reads_on_the_opposite_of_its_theme("button", || Button("          ", || {}));
    reads_on_the_opposite_of_its_theme("field", || {
        TextField("", State::new(String::new())).frame(160, 32)
    });
}

fn reads_on_the_opposite_of_its_theme(name: &str, view: fn() -> Element) {
    let gpu = match Gpu::headless() {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("no GPU, test skipped: {e:?}");
            return;
        }
    };
    for (scheme, behind, text) in [
        (ColorScheme::Dark, Color::White, 1.0),
        (ColorScheme::Light, Color::Black, 0.0),
    ] {
        let mut s = Surface::new(component(move || {
            view().frame(W as f32, H as f32).background(behind)
        }));
        s.set_system_appearance(scheme, None);
        s.resize(Size::new(W as f32, H as f32), 2.0);
        s.frame();
        let list = s.frame().clone();
        let frame = FrameInfo {
            width: W * 2,
            height: H * 2,
            scale: 2.0,
        };
        let img = render_to_rgba(&gpu, &list, frame);
        let i = ((H * W * 2 + W) * 4) as usize;
        let [r, g, b, _] = Color::rgb(
            f32::from(img[i]) / 255.0,
            f32::from(img[i + 1]) / 255.0,
            f32::from(img[i + 2]) / 255.0,
        )
        .to_linear_premultiplied();
        let l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let contrast = (f32::max(l, text) + 0.05) / (f32::min(l, text) + 0.05);
        assert!(contrast >= 4.5, "{name}, {scheme:?}: {contrast}");
    }
}

/// The placeholder of a field is faint, and shows on any picture about as well as on a window.
#[test]
fn a_placeholder_shows_on_the_opposite_of_its_theme() {
    let gpu = match Gpu::headless() {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("no GPU, test skipped: {e:?}");
            return;
        }
    };
    let contrast = |scheme: ColorScheme, behind: Paint, focused: bool| {
        let mut s = Surface::new(component(move || {
            TextField("HHHHHHHH", State::new(String::new()))
                .frame(160, 32)
                .frame(W as f32, H as f32)
                .background(behind.clone())
        }));
        s.set_system_appearance(scheme, None);
        s.resize(Size::new(W as f32, H as f32), 2.0);
        s.frame();
        if focused {
            let position = Point::new(W as f32 / 2.0, H as f32 / 2.0);
            let button = PointerButton::Primary;
            s.handle(InputEvent::PointerMoved { position });
            s.handle(InputEvent::PointerDown { position, button });
            s.handle(InputEvent::PointerUp { position, button });
            // Until the ring and the matter are there.
            for i in 1..60 {
                s.frame_at(veka::foundation::Instant::from_nanos(i * 16_666_667));
            }
        }
        let list = s.frame().clone();
        let frame = FrameInfo {
            width: W * 2,
            height: H * 2,
            scale: 2.0,
        };
        let img = render_to_rgba(&gpu, &list, frame);
        // The line through the middle of the letters, inside the field.
        let (mut least, mut most) = (1.0f32, 0.0f32);
        for x in (W - 126)..(W - 60) {
            let i = ((H * W * 2 + x) * 4) as usize;
            let [r, g, b, _] = Color::rgb(
                f32::from(img[i]) / 255.0,
                f32::from(img[i + 1]) / 255.0,
                f32::from(img[i + 2]) / 255.0,
            )
            .to_linear_premultiplied();
            let l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            (least, most) = (least.min(l), most.max(l));
        }
        (most + 0.05) / (least + 0.05)
    };
    for (scheme, behind) in [
        (ColorScheme::Dark, Color::White),
        (ColorScheme::Light, Color::Black),
    ] {
        for focused in [false, true] {
            let window = contrast(scheme, Token::WindowBackground.into(), focused);
            let picture = contrast(scheme, behind.into(), focused);
            println!("{scheme:?}, focused {focused}: window {window}, picture {picture}");
            assert!(
                picture >= 0.75 * window,
                "{scheme:?}, focused {focused}: {picture}, {window} on a window"
            );
        }
    }
}

/// A blurred material keeps the contrast of its text over any content, and lets no letters show through, even the
/// clearest. The thicker the level, the less of what is behind is seen.
#[test]
fn text_reads_on_every_level_of_the_blurred_material() {
    let gpu = match Gpu::headless() {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("no GPU, test skipped: {e:?}");
            return;
        }
    };
    let (w, h) = (240u32, 160u32);
    let channel = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let levels = [
        Thickness::UltraThin,
        Thickness::Thin,
        Thickness::Regular,
        Thickness::Thick,
        Thickness::UltraThick,
    ];
    for (scheme, text) in [(ColorScheme::Light, 0.0), (ColorScheme::Dark, 1.0)] {
        // The level over a color, or over lines of text.
        let render = |level: Thickness, behind: Option<Color>| {
            let mut s = Surface::new(component(move || {
                let line = || Text("PQRSTUVWXYZ 0123456789 view PQRSTUVWXYZ");
                let back = match behind {
                    Some(c) => Rectangle().fill(c).into_element(),
                    None => {
                        VStack![spacing: 4; line(), line(), line(), line(), line(), line(), line(), line()]
                            .into_element()
                    }
                };
                ZStack![back, Spacer().frame(180, 110).material_thickness(level)]
                    .frame(w as f32, h as f32)
                    .background(Token::WindowBackground)
            }));
            s.set_system_appearance(scheme, None);
            s.resize(Size::new(w as f32, h as f32), 1.0);
            s.frame();
            let list = s.frame().clone();
            let frame = FrameInfo {
                width: w,
                height: h,
                scale: 1.0,
            };
            render_to_rgba(&gpu, &list, frame)
        };
        let at = |x: u32, y: u32| ((y * w + x) * 4) as usize;
        let mut last = f32::MAX;
        for level in levels {
            let mut middle = Vec::new();
            for behind in [
                Color::White,
                Color::Black,
                Color::hex(0xF5A533),
                Color::hex(0x0A50C8),
            ] {
                let img = render(level, Some(behind));
                for y in (45..115).step_by(5) {
                    for x in (50..190).step_by(5) {
                        let c = &img[at(x, y)..];
                        let l = 0.2126 * channel(c[0]) + 0.7152 * channel(c[1]) + 0.0722 * channel(c[2]);
                        let contrast = (f32::max(l, text) + 0.05) / (f32::min(l, text) + 0.05);
                        assert!(
                            contrast >= 4.5,
                            "{scheme:?} {level:?} over {behind:?}: {contrast} at {x}, {y}"
                        );
                    }
                }
                let c = &img[at(120, 80)..];
                middle.push([0, 1, 2].map(|i| f32::from(c[i])));
            }
            // How far apart the orange and the blue still are.
            let apart: f32 = (0..3).map(|i| (middle[2][i] - middle[3][i]).abs()).sum();
            assert!(apart < last, "{scheme:?} {level:?}: {apart} after {last}");
            last = apart;

            let img = render(level, None);
            let green = |x: u32, y: u32| i32::from(img[at(x, y) + 1]);
            let (mut sum, mut n) = (0, 0);
            for y in 45..115 {
                for x in 50..190 {
                    sum += (2 * green(x, y) - green(x - 2, y) - green(x + 2, y)).abs();
                    n += 1;
                }
            }
            let strokes = sum as f32 / n as f32;
            let most = if scheme == ColorScheme::Light { 4.5 } else { 8.5 };
            assert!(strokes <= most, "{scheme:?} {level:?}: {strokes}");
        }
    }
}
