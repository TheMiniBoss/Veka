//! The built-in symbols: search them by name or keyword, and see them in every rendering mode, weight
//! and variable value. `cargo run --example symboles`

use veka::prelude::*;

fn cell(name: &str, level: f32) -> Element {
    VStack![spacing: 6;
        SystemImage(name).variable_value(level),
        Text(name.to_string())
            .font(Font::Caption2)
            .font_weight(Weight::Regular)
            .foreground(Token::Foreground.secondary()),
    ]
    .frame(110, 76)
}

pub fn vue() -> impl View {
    let query = State::new(String::new());
    let mode = State::new(SymbolRenderingMode::Hierarchical);
    let weight = State::new(400.0f64);
    let level = State::new(1.0f64);
    let q = query.get();
    let found = veka::symbols::search(&q);
    let total = found.len();
    // A name with variants (`bell.circle.fill`) is shown as it is, before the symbols it finds.
    let exact = (q.contains('.') && veka::symbols::exists(q.trim())).then(|| q.trim().to_string());
    // The first 600: a grid of every symbol is long to scroll anyway.
    let total = total + usize::from(exact.is_some());
    let names: Vec<String> = exact
        .into_iter()
        .chain(found.into_iter().take(600).map(|s| s.name.clone()))
        .collect();
    let shown = format!("{} of {total}", names.len());
    VStack![spacing: 12;
        HStack![spacing: 12;
            TextField("Search 5 500 symbols (trash, wifi, bell.circle.fill…)", query).frame_width(360),
            Text(shown).foreground(Token::Foreground.secondary()),
            Spacer(),
        ],
        Picker(
            "Rendering",
            mode,
            SymbolRenderingMode::ALL.map(|m| (m, m.name())),
        ),
        HStack![spacing: 12;
            Text(format!("Weight {:.0}", weight.get())).frame_width(90),
            Slider(weight, 100.0..=900.0).frame_width(180),
            Text("Variable value"),
            Slider(level, 0.0..=1.0).frame_width(160),
            Spacer(),
        ],
        ScrollView![LazyVGrid(
            vec![GridItem::adaptive(110.0)],
            ForEach(names, move |n| cell(n, level.get() as f32)),
        )]
        // The symbols' look, set around the grid only: the rest of the window keeps its own.
        .font(Font::Title)
        .font_weight(Weight(weight.get() as f32))
        .symbol_rendering_mode(mode.get())
        .foreground_style3(Color::Blue, Color::Orange, Color::Purple),
    ]
    .padding(20)
}

fn main() {
    let window = Window::new("Symbols").size(Size::new(900.0, 640.0));
    if let Err(e) = App::new().window_with(window, vue).run() {
        eprintln!("Veka : {e}");
        std::process::exit(1);
    }
}
