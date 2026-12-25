//! One height for the controls of a row, round icon-only buttons, and the sizes of `.control_size`.
//!
//! `VEKA_DUMP_DIR=dir` writes the pictures (`dir/*.rgba`, 1520 × 1040, twice the points).
//!
//! Without a GPU (nor a software one such as lavapipe or WARP), the tests stop without failing.

use veka::prelude::*;
use veka_render_wgpu::{FrameInfo, Gpu, render_to_rgba};

const W: u32 = 760;
const H: u32 = 520;

fn icons() -> Element {
    HStack![spacing: 10;
        ButtonWith(SystemImage("plus"), || {}).button_style(ButtonStyle::Prominent),
        ButtonWith(SystemImage("gearshape"), || {}),
        ButtonWith(SystemImage("trash"), || {}).button_style(ButtonStyle::Borderless),
        ButtonWith(Label("Share", "square.and.arrow.up"), || {}).label_style(LabelStyle::IconOnly),
        Button("Save", || {}).button_style(ButtonStyle::Prominent),
        ButtonWith(Label("Open", "folder"), || {}),
        Button("Cancel", || {}),
    ]
}

fn row() -> Element {
    let name = State::new("Aurora".to_string());
    let color = State::new("Blue".to_string());
    let shape = State::new(1i64);
    let count = State::new(2i64);
    HStack![spacing: 10;
        TextField("Name", name).frame_width(110),
        Picker("", color, ["Blue", "Green"].map(|c| (c.to_string(), c))).picker_style(PickerStyle::Menu),
        Picker("", shape, [(0, "Fit"), (1, "Fill")]).frame_width(130),
        Stepper("", count, 1..=4),
        Button("Apply", || {}),
        ButtonWith(SystemImage("arrow.clockwise"), || {}),
    ]
}

fn switches() -> Element {
    let on = State::new(true);
    let off = State::new(false);
    let value = State::new(0.6f64);
    HStack![spacing: 16;
        Toggle("", on),
        Toggle("", off),
        Slider(value, 0.0..=1.0).frame_width(160),
        ControlGroup(vec![
            ButtonWith(SystemImage("chevron.left"), || {}),
            ButtonWith(SystemImage("chevron.right"), || {}),
        ]),
        ProgressViewValue(0.45, 1.0).frame_width(120),
    ]
}

fn gallery() -> impl View {
    VStack![alignment: Alignment::Leading, spacing: 20;
        icons(),
        row(),
        switches(),
    ]
    .padding(24)
}

fn render(gpu: &Gpu, view: impl Fn() -> Element + 'static, scheme: ColorScheme, name: &str) -> Vec<u8> {
    let mut s = Surface::new(component(view));
    s.set_system_appearance(scheme, None);
    s.resize(Size::new(W as f32, H as f32), 2.0);
    let list = s.frame().clone();
    let img = render_to_rgba(
        gpu,
        &list,
        FrameInfo {
            width: W * 2,
            height: H * 2,
            scale: 2.0,
        },
    );
    if let Ok(dir) = std::env::var("VEKA_DUMP_DIR") {
        std::fs::write(format!("{dir}/{name}.rgba"), &img).expect("write");
    }
    img
}

#[test]
fn the_gallery_renders() {
    let Ok(gpu) = Gpu::headless() else { return };
    for (scheme, name) in [
        (ColorScheme::Light, "refined-light"),
        (ColorScheme::Dark, "refined-dark"),
    ] {
        let img = render(&gpu, || gallery().into_element(), scheme, name);
        assert_eq!(img.len(), (W * H * 16) as usize);
    }
}
