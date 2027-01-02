//! What is behind a view: blurred by `.backdrop`, and read by a shader of the app with `.backdrop_effect`.
//! `cargo run --example backdrop`; `-- mica`, `-- mica-alt` or `-- acrylic`: without the colored scene, over the
//! material of the system (Windows 11, macOS).

use veka::prelude::*;

pub fn scene() -> impl View {
    ZStack![
        Rectangle().fill(
            LinearGradient::new([Token::Indigo, Token::Teal])
                .from(UnitPoint::TOP_LEADING)
                .to(UnitPoint::BOTTOM_TRAILING)
        ),
        veka::ui::views::stack(
            Axis::Horizontal,
            Some(14.0),
            (0..40)
                .map(|i| {
                    Capsule()
                        .fill(if i % 2 == 0 { Color::White } else { Color::Black })
                        .frame(6, 260)
                })
                .collect(),
        )
        .rotation_effect(-20.0),
    ]
}

pub fn blurred() -> impl View {
    let strong = State::new(true);
    let s = strong.get();
    VStack![spacing: 10;
        Text("Backdrop blur").font(Font::Title2),
        Button(if s { "Blur less" } else { "Blur more" }, move || {
            with_animation(Animation::smooth(), || strong.toggle())
        }),
    ]
    .frame(260, 150)
    .backdrop(
        BackdropBlur::default()
            .radius(if s { 30.0 } else { 8.0 })
            .shape(Shape::RoundedRectangle(CornerRadii::all(24.0)))
            .tint(Token::WindowBackground, 0.35),
    )
}

/// A magnifier that a shader draws (`vk/lens.wgsl`).
pub fn lens() -> impl View {
    let near = State::new(false);
    let shader = Shader::new(include_str!("vk/lens.wgsl")).float(if near.get() { 3.0 } else { 1.6 });
    Text("")
        .frame(150, 150)
        .backdrop_effect(BackdropShader::new(shader).reach(75.0).shape(Shape::Circle))
        .on_tap(move || with_animation(Animation::smooth(), || near.toggle()))
}

fn panels() -> impl View {
    HStack![spacing: 48; component(blurred), component(lens)]
}

pub fn view() -> impl View {
    ZStack![component(scene), panels()]
}

fn main() {
    let material = match std::env::args().nth(1).as_deref() {
        Some("mica") => SystemBackdrop::Mica,
        Some("mica-alt") => SystemBackdrop::MicaAlt,
        Some("acrylic") => SystemBackdrop::Acrylic,
        _ => SystemBackdrop::None,
    };
    let window = Window::new("Backdrop")
        .size(Size::new(720.0, 420.0))
        .backdrop(material);
    let app = if material == SystemBackdrop::None {
        App::new().window_with(window, view)
    } else {
        App::new().window_with(window, panels)
    };
    if let Err(e) = app.run() {
        eprintln!("Veka: {e}");
        std::process::exit(1);
    }
}
