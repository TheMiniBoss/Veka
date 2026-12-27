//! Text on a still panel of matter ([`Material::panel`]): its waves stay visible, and quiet enough to read
//! small secondary text over them. With `VEKA_DUMP_DIR`, writes `panel-waves-<scheme>.rgba` (460 × 840).
//!
//! Without a GPU (not even a software one like lavapipe or WARP), the test stops without failing.

use veka::prelude::*;
use veka::ui::views::Material;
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
