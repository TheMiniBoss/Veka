//! A modern screen: a mosaic of tiles where one thing dominates. `cargo run --example modern_app`

use veka::graphics::CornerRadii;
use veka::prelude::*;

const PAGE: &str = "App.Page";
const HERO: &str = "App.Hero";

fn theme() -> Theme {
    let hero = |colors: [u32; 6]| MeshGradient::grid(3, 2, colors.map(Color::hex));
    Theme::new("App")
        .color(Token::Tint, Color::hex(0x0A78FF), Color::hex(0x3D9BFF))
        .color(Token::custom(PAGE), Color::hex(0xEFF1F6), Color::hex(0x0B0C10))
        .color(
            Token::custom(HERO),
            hero([0x0A5CFF, 0x1E90FF, 0x12B4FF, 0x3B2BD9, 0x0A78FF, 0x00D8D0]),
            hero([0x0A4AD0, 0x1670E0, 0x0E8FD0, 0x2E20B0, 0x0A60D8, 0x00A8A0]),
        )
}

/// A tile of Abstract Waves, still and neutral, with a wide margin and wide corners. No border and no line.
fn tile(content: impl View) -> Element {
    fill(content.into_element().padding(Spacing::Xl)).material(Material::panel().shape(corners()))
}

fn corners() -> Shape {
    Shape::RoundedRectangle(CornerRadii::all(32.0))
}

fn fill(content: Element) -> Element {
    content
        .frame_flex(Flex::new().max(f32::INFINITY), Flex::new().max(f32::INFINITY))
        .frame_alignment(Alignment2D::TOP_LEADING)
}

/// The one thing people came to see, far larger than the rest.
fn hero() -> Element {
    let content = VStack![alignment: Alignment::Leading, spacing: Spacing::Xs;
        HStack![
            Text("Left in December"),
            Spacer(),
            ButtonWith(Label("Add expense", "plus"), || {}),
        ],
        Spacer(),
        Text("€298.50").font(Font::System { size: 76.0, weight: Weight::SemiBold }),
        Text("€42 a day until Friday").font(Font::Title3),
    ]
    .foreground(Color::White);
    // The strong surface of the screen: colored waves over a gradient, behind the content.
    let waves = Rectangle()
        .fill(Color::Clear)
        .material(Material::abstract_waves().shape(corners()).chroma(Chroma::Always));
    fill(content.padding(Spacing::Xl))
        .background_view(ZStack![Rectangle().fill(Token::custom(HERO)), waves])
        .corner_radius(32.0)
}

/// A row is a button itself: its actions are in its context menu, not beside it.
fn row(symbol: &str, name: &str, day: &str, price: &str) -> Element {
    HStack![spacing: Spacing::Medium;
        SystemImage(symbol)
            .foreground(Color::White)
            .frame(40, 40)
            .background_shape(Token::Tint, Shape::Circle),
        VStack![alignment: Alignment::Leading, spacing: Spacing::Xxs;
            Text(name).font_weight(Weight::Medium),
            Text(day).font(Font::Footnote).foreground(Token::Foreground.secondary()),
        ],
        Spacer(),
        Text(price).font_weight(Weight::Medium),
    ]
    .on_tap(|| {})
    .context_menu(vec![Button("Edit", || {}), Button("Delete", || {})])
}

pub fn app() -> impl View {
    let latest = VStack![spacing: Spacing::Large;
        row("cart", "Groceries", "Today", "€54.20"),
        row("tram", "Train to Lyon", "Yesterday", "€32.00"),
        row("film", "Cinema", "Saturday", "€11.50"),
        Spacer(),
    ];
    VStack![spacing: Spacing::Large; hero(), tile(latest)]
        .padding(Spacing::Large)
        .background(Token::custom(PAGE))
        .theme(theme())
}

fn main() {
    App::new().window("Expenses", app).run().unwrap();
}
