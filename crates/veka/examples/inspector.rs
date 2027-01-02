//! An object inspector (step 14): a menu with sections, a submenu and shortcuts; a right click to copy or
//! paste the name; the color with its components in the row; a shortcut to record; the curve of the frames
//! with the tooltip of the hovered point; an object to drag onto a room, with the drop hint near the cursor.
//! `cargo run --example inspector` (same drawing as `vk/inspector.vk`, tested).

use veka::prelude::*;

const IMAGES: [f64; 8] = [16.4, 16.9, 17.1, 33.2, 16.6, 16.8, 18.0, 16.5];

pub fn view() -> impl View {
    let name = State::new("Lamp".to_string());
    let color = State::new(Color::rgb(1.0, 0.8, 0.3));
    let shortcut = State::new(Some((KeyEquivalent::Character('l'), Modifiers::CONTROL)));
    let hovered = State::new(None::<veka::charts::Value>);
    let attached = State::new("Nothing attached".to_string());
    let last = State::new("No action".to_string());
    let grid = State::new(true);

    let menu = Menu(
        "Object",
        vec![
            Section![
                "Create";
                Button("Lamp", move || name.set("Lamp".into())),
                Button("Camera", move || name.set("Camera".into())),
            ]
            .into_element(),
            Menu(
                "Color",
                vec![
                    Button("Red", move || color.set(Color::rgb(1.0, 0.25, 0.2))),
                    Button("Blue", move || color.set(Color::rgb(0.2, 0.45, 1.0))),
                ],
            ),
            Toggle("Grid", grid),
            Divider(),
            Button("Duplicate", move || last.set(format!("Duplicate {}", name.get())))
                .keyboard_shortcut(KeyEquivalent::Character('d'), Modifiers::COMMAND),
        ],
    );
    let field = TextField("Name", name).context_menu(vec![
        Button("Copy the name", move || veka::ui::set_clipboard_text(&name.get())),
        Button("Paste the name", move || {
            name.set(veka::ui::clipboard_text().unwrap_or_default())
        }),
    ]);
    let points = IMAGES.iter().enumerate();
    let marks = points.flat_map(|(i, ms)| [AreaMark(i as i64, *ms), LineMark(i as i64, *ms)]);
    let curve = Chart(marks.chain([RuleMarkY(16.7).foreground_style(Token::Green)]))
        .chart_x_axis(false)
        .chart_grid(grid.get())
        .chart_x_selection(hovered)
        .into_element()
        .frame_height(90);
    let hint = match hovered.get() {
        Some(veka::charts::Value::Number(i)) => format!("Frame {i}"),
        _ => "Hover the curve".into(),
    };
    let object = Text(name.get())
        .padding(10)
        .background_shape(Token::Fill, Shape::Capsule)
        .draggable(Payload::new("object", name.get()));
    let room = Text("Room")
        .frame(110, 44)
        .background(Token::Fill)
        .drop_destination(&["object"], move |items, _| {
            let n = items[0].as_text().unwrap_or_default().to_string();
            attached.set(format!("{n} attached to Room"));
        })
        .drop_hint(|items, _| {
            let n = items[0].as_text().unwrap_or_default();
            Some(DropHint::Label(format!("Attach {n} to Room")))
        });
    let lock = Text("Locked")
        .frame(110, 44)
        .background(Token::Fill)
        .drop_destination(&["object"], move |_, _| attached.set("?".into()))
        .drop_hint(|_, _| Some(DropHint::Refused("This group is locked".into())));

    VStack![alignment: Alignment::Leading, spacing: 12;
        HStack![menu, Spacer(), Text(last.get()).font(Font::Footnote)],
        field,
        ColorPicker("Color", color).inline_components(true),
        HStack![Text("Shortcut"), Spacer(), ShortcutRecorder(shortcut)],
        curve,
        Text(hint).font(Font::Footnote),
        HStack![spacing: 16; object, room, lock],
        Text(attached.get()),
    ]
    .padding(20)
}

#[allow(dead_code)]
fn main() {
    let window = Window::new("Inspector").size(Size::new(560.0, 640.0));
    if let Err(e) = App::new().window_with(window, view).run() {
        eprintln!("Veka: {e}");
        std::process::exit(1);
    }
}
