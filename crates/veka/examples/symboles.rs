//! The built-in symbols: search them by name or keyword, and see them in every rendering mode, weight
//! and variable value. `cargo run --example symboles`

use veka::prelude::*;

fn cell(name: &str, level: f32) -> Element {
    VStack![spacing: 6;
        SystemImage(name).variable_value(level).font(Font::Title),
        Text(name.to_string()).font(Font::Caption2).foreground(Token::Foreground.secondary()),
    ]
    .frame(96, 72)
}

pub fn vue() -> impl View {
    let query = State::new(String::new());
    let mode = State::new(SymbolRenderingMode::Hierarchical);
    let weight = State::new(400.0f64);
    let level = State::new(1.0f64);
    let found = veka::symbols::search(&query.get());
    let total = found.len();
    // The first 600: a grid of every symbol is long to scroll anyway.
    let names: Vec<String> = found.into_iter().take(600).map(|s| s.name.clone()).collect();
    VStack![spacing: 12;
        HStack![spacing: 12;
            TextField("Search 5 500 symbols", query).frame_width(260),
            Text(format!("{} of {total}", names.len())).foreground(Token::Foreground.secondary()),
        ],
        Picker(
            "Rendering",
            mode,
            SymbolRenderingMode::ALL.map(|m| (m, m.name())),
        ),
        HStack![spacing: 12;
            Text("Weight"),
            Slider(weight, 100.0..=900.0).frame_width(200),
            Text("Variable value"),
            Slider(level, 0.0..=1.0).frame_width(160),
        ],
        ScrollView![LazyVGrid(
            vec![GridItem::adaptive(96.0)],
            ForEach(names, move |n| cell(n, level.get() as f32)),
        )],
    ]
    .symbol_rendering_mode(mode.get())
    .font_weight(Weight(weight.get() as f32))
    .foreground_style3(Color::Blue, Color::Orange, Color::Purple)
    .padding(20)
}

fn main() {
    if let Err(e) = App::new().window("Symbols", vue).run() {
        eprintln!("Veka : {e}");
        std::process::exit(1);
    }
}
