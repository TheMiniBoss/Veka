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
            (5.0, 10.0)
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
