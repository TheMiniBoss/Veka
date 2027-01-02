//! The controls: `Toggle`, `Slider`, `Stepper`, `Picker` (segmented and as a menu) and `Divider`, which set a
//! shape live, and the three button styles. `cargo run --example controls` (same drawing as
//! `vk/controls.vk`, tested).

use veka::prelude::*;

pub fn view() -> impl View {
    let visible = State::new(true);
    let size = State::new(60.0f64);
    let count = State::new(3i64);
    let shape = State::new(0i64);
    let color = State::new("Blue".to_string());
    let tint = match color.get().as_str() {
        "Green" => Token::Green,
        "Orange" => Token::Orange,
        _ => Token::Blue,
    };
    let t = size.get() as f32;
    let one = move || match shape.get() {
        1 => RoundedRectangle(8).fill(tint.clone()).frame(t, t),
        2 => Capsule().fill(tint.clone()).frame(t * 1.4, t),
        _ => Circle().fill(tint.clone()).frame(t, t),
    };
    let shapes: Vec<Element> = if visible.get() {
        (0..count.get()).map(|_| one()).collect()
    } else {
        Vec::new()
    };
    VStack![spacing: 12;
        Text("Controls").font(Font::Title),
        Toggle("Show the shapes", visible),
        HStack![spacing: 12; Text("Size"), Slider(size, 20.0..=80.0).step(5.0)],
        Stepper(format!("Count: {}", count.get()), count, 1..=4),
        Picker("Shape", shape, [(0, "Circle"), (1, "Square"), (2, "Capsule")]),
        Picker("Color", color, ["Blue", "Green", "Orange"].map(|c| (c.to_string(), c))).picker_style(PickerStyle::Menu),
        HStack![spacing: 12;
            Button("Reset", move || {
                size.set(60.0);
                count.set(3);
            }),
            Button("Save", || {}).button_style(ButtonStyle::Prominent),
            Button("Help", || {}).button_style(ButtonStyle::Plain),
        ],
        Divider(),
        stack(Axis::Horizontal, Some(8.0), shapes).frame_height(110),
        Spacer(),
    ]
    .padding(24)
}

#[allow(dead_code)]
fn main() {
    let window = Window::new("Controls").size(Size::new(520.0, 520.0));
    if let Err(e) = App::new().window_with(window, view).run() {
        eprintln!("Veka: {e}");
        std::process::exit(1);
    }
}
