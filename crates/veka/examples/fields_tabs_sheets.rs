//! The third set of controls in Abstract Waves: text fields, a color picker, tabs, a long list with its scroll
//! bar and a sheet that grows out of its button. A toggle switches to the classic look.
//! `cargo run --example fields_tabs_sheets`.

use veka::prelude::*;

pub fn view() -> impl View {
    let name = State::new(String::new());
    let secret = State::new(String::new());
    let notes = State::new("Notes on\nseveral lines".to_string());
    let color = State::new(Color::hex(0x12b4ff));
    let tab = State::new(0i64);
    let sheet = State::new(false);
    let classic = State::new(false);
    let rows: Vec<Element> = (1..=40)
        .map(|i| Text(format!("Row {i}")).padding_hv(8, 4))
        .collect();
    let content = HStack![spacing: 24;
        VStack![spacing: 12;
            Text("Fields").font(Font::Headline),
            TextField("Name", name).frame_width(240),
            SecureField("Password", secret).frame_width(240),
            TextEditor(notes).frame(240, 80),
            ColorPicker("Color", color).into_element().frame_width(240),
            Button("Settings…", move || sheet.set(true)).sheet(
                sheet,
                VStack![spacing: 16;
                    Text("Settings").font(Font::Title),
                    Text("A sheet grows out of its button."),
                    Button("Done", move || sheet.set(false)).button_style(ButtonStyle::Prominent),
                ]
                .padding(32),
            ),
            Toggle("Classic look", classic),
            Spacer(),
        ],
        VStack![spacing: 12;
            TabView(tab, [
                (0i64, "General", Text("General settings").padding(20)),
                (1, "Look", Text("Look settings").padding(20)),
                (2, "Keys", Text("Key settings").padding(20)),
            ])
            .frame_height(160),
            ScrollView![stack(Axis::Vertical, Some(0.0), rows)].frame_height(200),
        ]
        .frame_width(320),
    ]
    .padding(24);
    content.control_style(if classic.get() {
        ControlStyle::Classic
    } else {
        ControlStyle::AbstractWaves
    })
}

#[allow(dead_code)]
fn main() {
    let window = Window::new("Fields, tabs and sheets").size(Size::new(680.0, 500.0));
    if let Err(e) = App::new().window_with(window, view).run() {
        eprintln!("Veka: {e}");
        std::process::exit(1);
    }
}
