//! A window entirely drawn by Veka: title bar, buttons, content. It moves, resizes and keeps the Snap Layouts
//! of Windows 11. `cargo run --example custom_window`

use veka::prelude::*;

fn window() -> impl View {
    let mut clicks = State::new(0);

    VStack![spacing: 0;
        TitleBar("Veka — custom window"),
        VStack![spacing: 16;
            Text("No system decoration").font(Font::Title2),
            Text("Drag the bar to move, double-click to maximize."),
            HStack![spacing: 12;
                RoundedRectangle(12).fill(Color::Blue).frame(80, 48),
                Capsule().fill(Color::Orange).frame(96, 48),
                Circle().fill(Color::Green).frame(48, 48),
            ],
            Button(format!("Clicks: {clicks}"), move || clicks += 1),
        ]
        .padding(24),
        Spacer(),
    ]
}

fn main() {
    let custom_window = Window::new("Veka")
        .size(Size::new(560.0, 380.0))
        .min_size(Size::new(360.0, 240.0))
        .chrome(Chrome::custom());
    if let Err(e) = App::new().window_with(custom_window, window).run() {
        eprintln!("Veka: {e}");
        std::process::exit(1);
    }
}
