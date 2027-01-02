//! Keyboard and focus (step 9): Tab goes from a cell to the next, Return on a cell adds 10, Ctrl+R (Cmd+R on
//! Mac) counts, Escape resets. `cargo run --example keyboard` (same drawing as `vk/keyboard.vk`, tested).

use veka::prelude::*;

fn tile(name: &'static str, color: Token, focus: State<Option<String>>, n: State<i64>) -> Element {
    ZStack![
        RoundedRectangle(12).fill(color).frame(100, 70),
        Text(name).font(Font::Headline).foreground(Color::White),
    ]
    .focusable()
    .focused_equals(focus, name.to_string())
    .on_key_press(KeyEquivalent::Enter, move |_| {
        n.update(|v| *v += 10);
        KeyPressResult::Handled
    })
}

pub fn view() -> impl View {
    let mut n = State::new(0i64);
    let focus = State::new(None::<String>);
    let current = focus.get().unwrap_or_else(|| "nothing".into());
    VStack![spacing: 16;
        Text("Tab: next box · Enter: +10 · Ctrl+R (Cmd+R on Mac): +1 · Escape: zero").font(Font::Caption),
        HStack![spacing: 12;
            tile("Red", Token::Red, focus, n),
            tile("Green", Token::Green, focus, n),
            tile("Blue", Token::Blue, focus, n),
        ],
        Text(format!("Focus: {current}")),
        Text(format!("Counter: {n}")).font(Font::Title),
        HStack![spacing: 12;
            Button("Count", move || n += 1)
                .keyboard_shortcut(KeyEquivalent::Character('r'), Modifiers::COMMAND),
            Button("Reset", move || n.set(0))
                .keyboard_shortcut(KeyEquivalent::Escape, Modifiers::NONE),
        ],
    ]
    .padding(24)
}

#[allow(dead_code)]
fn main() {
    if let Err(e) = App::new().window("KeyboardDemo", view).run() {
        eprintln!("Veka: {e}");
        std::process::exit(1);
    }
}
