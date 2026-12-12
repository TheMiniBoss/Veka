//! Shared data on screen: a view drawn from a preference, and a model read through the environment.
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

fn blue(p: [u8; 4]) -> bool {
    p[2] > 200 && p[0] < 60 && p[1] < 60
}

struct Width;
impl PreferenceKey for Width {
    type Value = f32;
    fn default_value() -> f32 {
        0.0
    }
    fn reduce(value: &mut f32, next: f32) {
        *value += next;
    }
}

#[test]
fn une_barre_dessinee_depuis_une_preference() {
    let gpu = match Gpu::headless() {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("no GPU, test skipped: {e:?}");
            return;
        }
    };
    let scale = 2.0;
    let model = Shared::new(0xff0000u32);
    let row = component(|| {
        let color = Environment::object::<u32>().map_or(0x000000, |m| m.get());
        Rectangle().fill(Color::hex(color)).frame(40, 20)
    });
    let view = VStack![alignment: Alignment::Leading, spacing: 10;
        HStack![spacing: 0;
            Spacer().frame(30, 10).preference::<Width>(30.0),
            Spacer().frame(50, 10).preference::<Width>(50.0),
            Spacer(),
        ]
        .frame(200, 20)
        .background_preference_value::<Width>(|w| HStack![Rectangle().fill(Color::hex(0x0000ff)).frame(w, 20), Spacer()]),
        row.environment_object(model.clone()),
        Spacer(),
    ]
    .padding(20)
    .background(Color::White);
    let mut surface = Surface::new(view);
    surface.resize(Size::new(300.0, 200.0), scale);
    surface.frame();
    model.set(0x00ff00);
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
    // The stack (200 wide) is centered: it starts at 50. The bar behind is 80 wide (30 + 50).
    assert!(blue(at(60.0, 30.0)), "{:?}", at(60.0, 30.0));
    assert!(blue(at(125.0, 30.0)));
    assert!(!blue(at(140.0, 30.0)));
    // The row read the model again: green.
    let g = at(60.0, 60.0);
    assert!(g[1] > 200 && g[0] < 60 && g[2] < 60, "{g:?}");
}
