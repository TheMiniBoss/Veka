//! Blend modes: the same pattern in each cell, blended with the gradient of the cell by a different mode; at
//! the bottom, an opacity without and with `compositing_group`. `cargo run --example blend_modes` (same drawing as
//! `vk/fusion.vk`, tested).

use veka::prelude::*;

pub fn cell(mode: BlendMode, angle: f32) -> impl View {
    let circle = |c: Token, x: f32, y: f32| Circle().fill(c).frame(56, 56).offset(x, y);
    VStack![spacing: 6;
        ZStack![
            RoundedRectangle(12.0).fill(
                LinearGradient::new([Token::Yellow, Token::Teal])
                    .from(UnitPoint::TOP_LEADING)
                    .to(UnitPoint::BOTTOM_TRAILING)
            ),
            ZStack![circle(Token::Pink, -14.0, -8.0), circle(Token::Indigo, 14.0, 8.0)]
                .rotation_effect(angle)
                .blend_mode(mode),
        ]
        .frame(120, 96)
        // The blend stays in the cell (cutouts do not go through the window).
        .compositing_group(),
        Text(mode.name()).font(Font::Caption),
    ]
}

fn circles() -> Element {
    ZStack![
        Circle().fill(Token::Blue).frame(60, 60).offset(-18.0, 0.0),
        Circle().fill(Token::Blue).frame(60, 60).offset(18.0, 0.0),
    ]
    .frame(120, 64)
}

pub fn opacity(group: bool) -> impl View {
    if group {
        VStack![spacing: 6;
            circles().compositing_group().opacity(0.5),
            Text("compositingGroup().opacity(0.5)").font(Font::Caption),
        ]
    } else {
        VStack![spacing: 6;
            circles().opacity(0.5),
            Text("opacity(0.5)").font(Font::Caption),
        ]
    }
}

pub fn view() -> impl View {
    let turn = State::new(0.0f32);
    let angle = turn.get();
    let rows = (0..3)
        .map(|r| {
            veka::ui::views::stack(
                Axis::Horizontal,
                Some(10.0),
                (0..7)
                    .map(|c| component(move || cell(BlendMode::ALL[r * 7 + c], angle)))
                    .collect(),
            )
        })
        .collect::<Vec<_>>();
    ZStack![
        Rectangle().fill(Token::WindowBackground),
        veka::ui::views::stack(
            Axis::Vertical,
            Some(16.0),
            [HStack![spacing: 16;
                Text("Blend modes").font(Font::Title2),
                Button("Rotate", move || {
                    let mut turn = turn;
                    with_animation(Animation::smooth(), move || turn += 90.0)
                }),
            ],]
            .into_iter()
            .chain(rows)
            .chain([HStack![spacing: 40;
                component(|| opacity(false)),
                component(|| opacity(true)),
            ]])
            .collect(),
        )
        .padding(24),
    ]
}

fn main() {
    let window = Window::new("Blend modes").size(Size::new(980.0, 600.0));
    if let Err(e) = App::new().window_with(window, view).run() {
        eprintln!("Veka: {e}");
        std::process::exit(1);
    }
}
