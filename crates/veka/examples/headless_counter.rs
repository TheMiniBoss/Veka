//! The step 1 example.
//!
//! The version of `counter` without a window: it simulates three clicks and prints the draw list. `cargo run
//! --example headless_counter`

use veka::prelude::*;
use veka::ui::{InputEvent, PointerButton};

fn counter() -> impl View {
    let mut clicks = State::new(0);

    VStack![spacing: 16;
        Text("Hello Veka").font(Font::Title),
        HStack![spacing: 12;
            RoundedRectangle(12).fill(Color::Blue).frame(80, 48),
            Capsule().fill(Color::Orange).frame(96, 48),
            Circle().fill(Color::Green).frame(48, 48),
        ],
        Button(format!("Clicks: {clicks}"), move || clicks += 1),
    ]
    .padding(24)
}

fn main() {
    let mut surface = Surface::new(component(counter));
    surface.resize(Size::new(480.0, 320.0), 2.0);
    surface.frame();

    let button = surface.rects_of("Button")[0].center();
    for _ in 0..3 {
        surface.handle(InputEvent::PointerDown {
            position: button,
            button: PointerButton::Primary,
        });
        surface.handle(InputEvent::PointerUp {
            position: button,
            button: PointerButton::Primary,
        });
    }
    let list = surface.frame();
    println!("{list}");
    println!("Texts: {:?}", surface.texts());
}
