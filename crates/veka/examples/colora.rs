//! Colora: theme tokens, the five gradients, a theme of one's own, light / dark mode and color adjustments.
//! `cargo run --example colora`

use veka::prelude::*;

const PALETTE: [Token; 12] = [
    Token::Red,
    Token::Orange,
    Token::Yellow,
    Token::Green,
    Token::Mint,
    Token::Teal,
    Token::Cyan,
    Token::Blue,
    Token::Indigo,
    Token::Purple,
    Token::Pink,
    Token::Brown,
];

fn swatches() -> Element {
    let dots = PALETTE
        .iter()
        .map(|t| Circle().fill(t.clone()).frame(28, 28))
        .collect();
    veka::ui::views::stack(Axis::Horizontal, Some(8.0), dots)
}

fn card(title: &str, paint: impl Into<Paint>) -> Element {
    VStack![spacing: 6;
        RoundedRectangle(14).fill(paint).frame(112, 84),
        Text(title).font(Font::Footnote),
    ]
}

fn gradients() -> Element {
    let arc = [
        Token::Red,
        Token::Yellow,
        Token::Green,
        Token::Cyan,
        Token::Blue,
        Token::Purple,
        Token::Red,
    ];
    let mesh_colors = MeshGradient::grid(
        3,
        3,
        [
            Color::hex(0xFF2D55),
            Color::hex(0xFF9500),
            Color::hex(0xFFCC00),
            Color::hex(0xAF52DE),
            Color::hex(0xFFFFFF),
            Color::hex(0x34C759),
            Color::hex(0x5856D6),
            Color::hex(0x007AFF),
            Color::hex(0x00C7BE),
        ],
    );
    HStack![spacing: 12;
        card(
            "Linear",
            LinearGradient::new([Token::Blue, Token::Purple])
                .from(UnitPoint::TOP_LEADING)
                .to(UnitPoint::BOTTOM_TRAILING),
        ),
        card("Radial", RadialGradient::new([Token::Yellow, Token::Orange, Token::Red], 60.0)),
        card("Elliptical", EllipticalGradient::new([Color::White, Color::hex(0x5AC8FA), Color::hex(0x0040DD)])),
        card("Angular", AngularGradient::new(arc)),
        card("Mesh", mesh_colors),
    ]
}

fn brand() -> Theme {
    Theme::new("Brand")
        .color(Token::Tint, Color::hex(0xFF6A00), Color::hex(0xFF8A33))
        .color(
            Token::custom("Brand.Banner"),
            LinearGradient::new([Color::hex(0xFF6A00), Color::hex(0xFF2D55)]),
            LinearGradient::new([Color::hex(0x7A2E00), Color::hex(0x4A0018)]),
        )
}

pub fn view() -> impl View {
    // 0 = as the system, 1 = light, 2 = dark.
    let mode = State::new(0);
    let gray = State::new(false);
    let label = match mode.get() {
        0 => "Mode: system",
        1 => "Mode: light",
        _ => "Mode: dark",
    };

    let content = VStack![spacing: 20;
        Text("Colora").font(Font::LargeTitle),
        VStack![spacing: 8;
            Text("Tokens").font(Font::Headline),
            swatches(),
        ],
        VStack![spacing: 8;
            Text("Gradients (Oklab)").font(Font::Headline),
            gradients(),
        ],
        VStack![spacing: 8;
            Text("\"Brand\" theme on this part").font(Font::Headline),
            HStack![spacing: 12;
                Button("Submit", || {}),
                Capsule().fill(Token::custom("Brand.Banner")).frame(160, 36),
            ]
            .theme(brand()),
        ],
        HStack![spacing: 12;
            Button(label, move || mode.update(|m| *m = (*m + 1) % 3)),
            Button(if gray.get() { "Colors" } else { "Grayscale" }, move || gray.update(|g| *g = !*g)),
        ],
    ]
    .padding(24);

    let content = if gray.get() {
        content.grayscale(1.0)
    } else {
        content
    };
    // The whole window follows the chosen mode, title bar of the system included.
    let mode = match mode.get() {
        1 => Some(ColorScheme::Light),
        2 => Some(ColorScheme::Dark),
        _ => None,
    };
    ZStack![Rectangle().fill(Token::WindowBackground), content].preferred_color_scheme(mode)
}

fn main() {
    let window = Window::new("Colora").size(Size::new(680.0, 520.0));
    if let Err(e) = App::new().window_with(window, view).run() {
        eprintln!("Veka: {e}");
        std::process::exit(1);
    }
}
