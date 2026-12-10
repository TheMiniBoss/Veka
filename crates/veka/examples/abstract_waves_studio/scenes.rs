//! Use cases for the controls, more or less complex: the chosen control is seen among others, as in an app.

use crate::lab::Values;
use veka::prelude::*;
use veka::ui::views::{ButtonStyle, PickerStyle};

/// The levels of the use cases.
pub const SCENES: [&str; 3] = ["Simple", "Medium", "Complex"];

fn leading(e: Element) -> Element {
    HStack![spacing: 0; e, Spacer()]
}

fn card(content: Element, ink: Color) -> Element {
    content
        .padding(18)
        .background_shape(ink.opacity(0.06), Shape::RoundedRectangle(CornerRadii::all(18.0)))
}

/// A sign-in form: two fields, a toggle, two buttons.
fn simple(v: Values, ink: Color) -> Element {
    card(
        VStack![alignment: Alignment::Leading, spacing: 12;
            Text("Sign in").font(Font::Title).foreground(ink),
            TextField("Email", v.name).frame_width(300),
            SecureField("Password", v.secret).frame_width(300),
            Toggle("Keep me signed in", v.on).frame_width(300),
            HStack![spacing: 10;
                Spacer(),
                Button("Cancel", || {}),
                Button("Sign in", || {}).button_style(ButtonStyle::Prominent),
            ]
            .frame_width(300),
        ],
        ink,
    )
}

/// A settings window: tabs, toggles, a slider, a stepper, a menu picker, a tooltip, buttons.
fn medium(v: Values, ink: Color) -> Element {
    let general = VStack![alignment: Alignment::Leading, spacing: 12;
        Toggle("Notifications", v.on).frame_width(320),
        HStack![spacing: 10; Text("Volume").foreground(ink), Slider(v.level, 0.0..=100.0)].frame_width(320),
        Stepper(format!("Copies: {}", v.count.get()), v.count, 0..=10).frame_width(320),
        Picker("Size", v.size, ["Small", "Medium", "Large"].map(|s| (s.to_string(), s)))
            .picker_style(PickerStyle::Menu)
            .frame_width(320),
    ]
    .padding(14);
    let look = VStack![alignment: Alignment::Leading, spacing: 12;
        Picker("", v.segment, ["Day", "Week", "Month", "Year"].map(|s| (s.to_string(), s))),
        ColorPicker("Accent", v.color).into_element().frame_width(320),
    ]
    .padding(14);
    card(
        VStack![alignment: Alignment::Leading, spacing: 12;
            Text("Settings").font(Font::Title).foreground(ink),
            TabView(v.tab, [
                (0i64, "General", general),
                (1, "Look", look),
                (2, "Keys", Text("Key settings").padding(20)),
            ])
            .frame(360, 230),
            HStack![spacing: 10;
                Button("Help", || {}).button_style(ButtonStyle::Plain).help("Opens the guide"),
                Spacer(),
                Button("Revert", || {}),
                Button("Apply", || {}).button_style(ButtonStyle::Prominent),
            ]
            .frame_width(360),
        ],
        ink,
    )
}

/// A dense inspector beside a list: every kind of control at once, menus, a popover and a sheet.
fn complex(v: Values, ink: Color) -> Element {
    let rows: Vec<Element> = (1..=30)
        .map(|i| leading(Text(format!("Layer {i}")).foreground(ink).padding_hv(8.0, 4.0)))
        .collect();
    let list = ScrollView![stack(Axis::Vertical, Some(0.0), rows)]
        .frame(150, 330)
        .context_menu(vec![
            Button("Duplicate", move || v.last.set("Duplicate".into())),
            Button("Delete", move || v.last.set("Delete".into())),
        ]);
    let inspector = VStack![alignment: Alignment::Leading, spacing: 10;
        HStack![spacing: 8;
            Text("Inspector").font(Font::Headline).foreground(ink),
            Spacer(),
            Menu("Actions", vec![
                Button("Rename", move || v.last.set("Rename".into())),
                Menu("Share", vec![
                    Button("Mail", move || v.last.set("Share / Mail".into())),
                    Button("Messages", move || v.last.set("Share / Messages".into())),
                ]),
            ]),
        ],
        TextField("Name", v.name),
        TextEditor(v.notes).frame_height(60),
        Picker("", v.segment, ["Day", "Week", "Month"].map(|s| (s.to_string(), s))),
        HStack![spacing: 8; Text("Opacity").foreground(ink), Slider(v.level, 0.0..=100.0)],
        Toggle("Visible", v.on),
        Stepper(format!("Copies: {}", v.count.get()), v.count, 0..=10),
        ColorPicker("Fill", v.color).into_element(),
        HStack![spacing: 8;
            Button("Details", move || v.popover.toggle()).popover(
                v.popover,
                VStack![alignment: Alignment::Leading, spacing: 6;
                    Text("Details").font(Font::Headline),
                    Text("A popover in a dense screen.").font(Font::Footnote),
                ]
                .padding(14)
                .frame_width(200),
            ),
            Spacer(),
            Button("Export…", move || v.sheet.set(true))
                .button_style(ButtonStyle::Prominent)
                .sheet(
                    v.sheet,
                    VStack![spacing: 14;
                        Text("Export").font(Font::Title),
                        Picker("Size", v.size, ["Small", "Medium", "Large"].map(|s| (s.to_string(), s)))
                            .picker_style(PickerStyle::Menu),
                        HStack![spacing: 10;
                            Button("Cancel", move || v.sheet.set(false)),
                            Button("Export", move || v.sheet.set(false)).button_style(ButtonStyle::Prominent),
                        ],
                    ]
                    .padding(28),
                ),
        ],
    ]
    .frame_width(280);
    card(HStack![spacing: 14; list, inspector], ink)
}

/// The use case of `level` (one of [`SCENES`]).
pub fn scene(level: &str, v: Values, ink: Color) -> Element {
    match level {
        "Medium" => medium(v, ink),
        "Complex" => complex(v, ink),
        _ => simple(v, ink),
    }
}
