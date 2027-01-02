//! A transparent window: the desktop shows around the card and through the disc. `cargo run --example
//! transparent_window`

use veka::prelude::*;

fn view() -> impl View {
    let mut clicks = State::new(0);

    VStack![spacing: 16;
        HStack![
            Text("Veka — transparent window").font(Font::Headline),
            Spacer(),
            WindowButton(WindowControl::Close),
        ]
        .window_drag_area(),
        Text("All around is the desktop."),
        HStack![spacing: 12;
            Circle().fill(Color::rgba(0.0, 0.48, 1.0, 0.5)).frame(64, 64),
            Button(format!("Clicks: {clicks}"), move || clicks += 1),
        ],
    ]
    .padding(24)
    // The window background of the theme: light or dark as the text (a fixed white made the white text of
    // dark mode unreadable).
    .background_shape(
        Token::WindowBackground,
        Shape::RoundedRectangle(CornerRadii::all(16.0)),
    )
    .padding(16)
}

fn main() {
    let transparent_window = Window::new("Transparent Veka")
        .size(Size::new(440.0, 240.0))
        .chrome(Chrome::transparent());
    if let Err(e) = App::new().window_with(transparent_window, view).run() {
        eprintln!("Veka: {e}");
        std::process::exit(1);
    }
}
