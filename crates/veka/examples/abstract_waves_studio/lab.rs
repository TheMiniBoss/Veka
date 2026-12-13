//! The controls of the studio (once the Design Lab): the list of controls, the stage (normal, large, in a
//! use case), the options, the tuning inspector and the checklist; and the whole studio's window.

use veka::prelude::*;
use veka::ui::views::{ButtonStyle, PickerStyle};
use veka::ui::window::{TitleBarStyle, WindowControlsPreview};
use veka::ui::{ControlKind, ControlStyle, ControlTuning};

/// One control of the lab: its name, what it is, what to check on it, and the kind its tuning targets.
pub struct Specimen {
    pub name: &'static str,
    pub about: &'static str,
    pub checks: &'static [&'static str],
    pub kind: ControlKind,
}

/// Every control, in the order of the list.
pub const SPECIMENS: &[Specimen] = &[
    Specimen {
        name: "Button",
        about: "A capsule of calm matter over a light neutral base.",
        checks: &[
            "At rest: still matter, no flowing waves.",
            "Press: it swells with a spring, the matter dents and a pulse goes through it.",
            "Release: it settles back without bouncing too much.",
            "Disabled: lighter, no press.",
        ],
        kind: ControlKind::Button,
    },
    Specimen {
        name: "Prominent button",
        about: "The main action of a screen: the spectrum under the matter, a white label.",
        checks: &[
            "The label stays readable on every background.",
            "The colors follow the tint (Veka's logo gradient by default).",
            "Press: same swell and pulse as the button.",
        ],
        kind: ControlKind::ProminentButton,
    },
    Specimen {
        name: "Plain button",
        about: "The label alone, in the accent color, in both looks.",
        checks: &["No matter at all.", "The label takes the tint."],
        kind: ControlKind::Button,
    },
    Specimen {
        name: "Toggle",
        about: "Flat at rest, the spectrum when on; the knob turns into matter while held.",
        checks: &[
            "Off and on at rest: flat, no matter.",
            "Hold the knob: it turns into matter and stretches.",
            "Release: it slides, switches and turns back flat.",
        ],
        kind: ControlKind::Toggle,
    },
    Specimen {
        name: "Slider",
        about: "The filled part in the spectrum; the knob becomes a swelling magnifying lens while held.",
        checks: &[
            "At rest: flat track, white knob.",
            "Drag: the knob is a lens that magnifies the track under it.",
            "Release: it shrinks back to a white knob.",
        ],
        kind: ControlKind::Slider,
    },
    Specimen {
        name: "Stepper",
        about: "Two halves; the pressed half lights up in matter.",
        checks: &[
            "Press minus, then plus: only the pressed half turns into matter.",
            "The value stops at the ends of its range (0 to 10).",
        ],
        kind: ControlKind::Stepper,
    },
    Specimen {
        name: "Segmented picker",
        about: "The selection slides as a drop stretched toward the chosen segment.",
        checks: &[
            "At rest: a flat selection.",
            "Choose another segment: the selection becomes matter while it moves, then flat again.",
            "Press a segment: it turns into matter while held.",
        ],
        kind: ControlKind::SegmentedPicker,
    },
    Specimen {
        name: "Menu picker",
        about: "A button of matter whose menu morphs out of it.",
        checks: &[
            "The button looks like a Button.",
            "Click: the capsule grows into the menu with a spring, its rows fade in once it is mostly there.",
            "Choose: the menu shrinks back into the button, the choice is applied.",
            "Escape or a click beside it closes it the same way.",
        ],
        kind: ControlKind::MenuButton,
    },
    Specimen {
        name: "Menu",
        about: "A button that opens a menu of actions, morphing out of the button.",
        checks: &[
            "Click: the menu leaves the button with its exact capsule shape and grows into place.",
            "A row runs its action and the menu shrinks back into the button.",
            "The divider and the submenu show inside the matter.",
        ],
        kind: ControlKind::Menu,
    },
    Specimen {
        name: "Context menu",
        about: "A right click on the card opens a menu that morphs from the pointer.",
        checks: &[
            "Right click on the card: the menu grows from the point clicked.",
            "Right click elsewhere on the card: it opens again from the new point.",
            "A row runs its action and the menu closes.",
        ],
        kind: ControlKind::Menu,
    },
    Specimen {
        name: "Popover",
        about: "A bubble of matter that morphs out of its button.",
        checks: &[
            "Click the button: the popover grows out of it with a spring.",
            "Its content stays readable on every background.",
            "Click beside it or press Escape: it shrinks back into the button.",
        ],
        kind: ControlKind::Popover,
    },
    Specimen {
        name: "Tooltip",
        about: "Hover the button: its help shows as a small surface of matter.",
        checks: &[
            "Hover and wait: the tooltip appears near the pointer.",
            "Its text is readable; it fades out when the pointer leaves.",
        ],
        kind: ControlKind::Tooltip,
    },
    Specimen {
        name: "Text field",
        about: "Flat at rest; with the focus, a pane of matter and a ring of the spectrum.",
        checks: &[
            "At rest: a flat field, the placeholder readable.",
            "Click in it: the pane turns into matter and the spectrum ring appears.",
            "Type: the text stays sharp and readable over the matter.",
            "Click outside or press Tab: it goes back flat.",
        ],
        kind: ControlKind::TextField,
    },
    Specimen {
        name: "Secure field",
        about: "A text field whose characters are hidden.",
        checks: &[
            "Same focus as the text field: matter pane and spectrum ring.",
            "The characters are hidden as you type.",
        ],
        kind: ControlKind::TextField,
    },
    Specimen {
        name: "Text editor",
        about: "Several lines of text, with the same focus as the fields.",
        checks: &[
            "Focus: matter pane and spectrum ring around the whole editor.",
            "Return adds a line; long text scrolls inside.",
        ],
        kind: ControlKind::TextField,
    },
    Specimen {
        name: "Tab view",
        about: "The tabs are a segmented capsule above the page.",
        checks: &[
            "The selected tab is shown like a segmented picker's selection.",
            "Choose another tab: the selection slides as matter, the page changes.",
        ],
        kind: ControlKind::SegmentedPicker,
    },
    Specimen {
        name: "Color picker",
        about: "A round swatch; its editor is a popover that morphs out of it.",
        checks: &[
            "The swatch shows the current color.",
            "Click: the editor grows out of the swatch.",
            "Change the color: the swatch follows; close and it shrinks back.",
        ],
        kind: ControlKind::Popover,
    },
    Specimen {
        name: "Scroll bar",
        about: "A thin thumb at rest; held, it turns into tinted matter.",
        checks: &[
            "Scroll with the wheel: the thin thumb shows the position.",
            "Hold the thumb and drag: it turns into tinted matter and swells.",
            "Release: it goes back thin.",
        ],
        kind: ControlKind::ScrollBar,
    },
    Specimen {
        name: "Sheet",
        about: "A sheet that grows out of the button that opens it.",
        checks: &[
            "Click the button: it turns into the sheet (it fades away as the sheet grows out of it), and back on Done.",
            "Done or Escape: it shrinks back into the button.",
        ],
        kind: ControlKind::Sheet,
    },
    Specimen {
        name: "Window buttons",
        about: "The traffic lights of macOS and the buttons of Windows, for a custom title bar.",
        checks: &[
            "At rest: flat lights with a hairline rim, no glyph.",
            "Pointer over one light: the three lights catch a little light and show their glyphs.",
            "Hold ⌥ over the green light: its glyph becomes « + » (maximize).",
            "Press: the light turns into matter of its color and swells; release settles it back.",
            "Windows buttons: a soft capsule under the pointer, red for close, matter while pressed.",
            "Disabled: gray lights, no glyph, no press.",
        ],
        kind: ControlKind::WindowButton,
    },
];

/// The looks a control can be seen in.
pub const LOOKS: [&str; 3] = ["Abstract Waves", "Classic", "Both"];
/// How the control is shown: alone, large (a magnified copy beside it), or in a use case.
pub const VIEWS: [&str; 3] = ["Normal", "Large", "In context"];
/// How large the magnified copy is.
pub const ZOOMS: [&str; 2] = ["×2", "×3"];
/// The backgrounds of the stage.
pub const BACKGROUNDS: [&str; 3] = ["Dark", "Light", "Color"];
/// The tints: none (Veka's gradient), or an app tint.
pub const TINTS: [(&str, u32); 4] = [
    ("Veka", 0),
    ("Orange", 0xff8a3d),
    ("Green", 0x34c759),
    ("Pink", 0xff3276),
];

/// What the lab shows: the control, how, and the values of the controls.
#[derive(Clone, Debug, PartialEq)]
pub struct Lab {
    pub index: usize,
    pub look: String,
    pub background: String,
    pub tint: String,
    pub disabled: bool,
    pub view: String,
    pub zoom: String,
    pub scene: String,
    /// The material's settings instead of a control.
    pub material: bool,
}

impl Default for Lab {
    fn default() -> Self {
        Self {
            index: 0,
            look: LOOKS[0].into(),
            background: BACKGROUNDS[0].into(),
            tint: TINTS[0].0.into(),
            disabled: false,
            view: VIEWS[0].into(),
            zoom: ZOOMS[0].into(),
            scene: crate::scenes::SCENES[0].into(),
            material: false,
        }
    }
}

/// The values the controls change, shared by both looks.
#[derive(Clone, Copy)]
pub struct Values {
    pub on: State<bool>,
    pub level: State<f64>,
    pub count: State<i64>,
    pub segment: State<String>,
    pub size: State<String>,
    pub presses: State<i64>,
    pub last: State<String>,
    pub popover: State<bool>,
    pub name: State<String>,
    pub secret: State<String>,
    pub notes: State<String>,
    pub tab: State<i64>,
    pub color: State<Color>,
    pub sheet: State<bool>,
}

fn leading(e: Element) -> Element {
    HStack![spacing: 0; e, Spacer()]
}

/// The control of `index`, in its own frame.
fn specimen(index: usize, v: Values) -> Element {
    let press = move || v.presses.update(|n| *n += 1);
    match index {
        0 => Button("Continue", press),
        1 => Button("Save changes", press).button_style(ButtonStyle::Prominent),
        2 => Button("Learn more", press).button_style(ButtonStyle::Plain),
        3 => Toggle("Notifications", v.on).frame_width(260),
        4 => Slider(v.level, 0.0..=100.0).frame_width(260),
        5 => Stepper("Copies", v.count, 0..=10).frame_width(260),
        6 => Picker(
            "",
            v.segment,
            ["Day", "Week", "Month", "Year"].map(|s| (s.to_string(), s)),
        ),
        7 => Picker(
            "Size",
            v.size,
            ["Small", "Medium", "Large"].map(|s| (s.to_string(), s)),
        )
        .picker_style(PickerStyle::Menu),
        8 => Menu(
            "Actions",
            vec![
                Button("Duplicate", move || v.last.set("Duplicate".into())),
                Button("Rename", move || v.last.set("Rename".into())),
                Divider(),
                Menu(
                    "Share",
                    vec![
                        Button("Mail", move || v.last.set("Share / Mail".into())),
                        Button("Messages", move || v.last.set("Share / Messages".into())),
                    ],
                ),
                Divider(),
                Button("Delete", move || v.last.set("Delete".into())),
            ],
        ),
        9 => Text("Right click here")
            .font(Font::Footnote)
            .frame(240, 110)
            .background_shape(
                Color::Gray.opacity(0.18),
                Shape::RoundedRectangle(CornerRadii::all(14.0)),
            )
            .context_menu(vec![
                Button("Copy", move || v.last.set("Copy".into())),
                Button("Paste", move || v.last.set("Paste".into())),
                Divider(),
                Button("Get info", move || v.last.set("Get info".into())),
            ]),
        10 => Button("Show details", move || v.popover.toggle()).popover(
            v.popover,
            VStack![alignment: Alignment::Leading, spacing: 6;
                Text("Details").font(Font::Headline),
                Text("A popover made of matter.").font(Font::Footnote),
                Button("Close", move || v.popover.set(false)),
            ]
            .padding(14)
            .frame_width(220),
        ),
        11 => Button("Hover me", press).help("A tooltip made of matter"),
        12 => TextField("Name", v.name).frame_width(260),
        13 => SecureField("Password", v.secret).frame_width(260),
        14 => TextEditor(v.notes).frame(260, 100),
        15 => TabView(
            v.tab,
            [
                (0i64, "General", Text("General settings").padding(20)),
                (1, "Look", Text("Look settings").padding(20)),
                (2, "Keys", Text("Key settings").padding(20)),
            ],
        )
        .frame(300, 150),
        16 => ColorPicker("Color", v.color).into_element().frame_width(260),
        17 => ScrollView![stack(
            Axis::Vertical,
            Some(0.0),
            (1..=40)
                .map(|i| leading(Text(format!("Row {i}")).padding_hv(8.0, 4.0)))
                .collect(),
        )]
        .frame(260, 180),
        19 => {
            let act = move |a: WindowAction| v.last.set(format!("{a:?}"));
            VStack![spacing: 18;
                WindowControlsPreview(TitleBarStyle::Mac, act),
                WindowControlsPreview(TitleBarStyle::Windows, act),
            ]
        }
        _ => Button("Open settings", move || v.sheet.set(true)).sheet(
            v.sheet,
            VStack![spacing: 16;
                Text("Settings").font(Font::Title),
                Text("A sheet grows out of its button."),
                Button("Done", move || v.sheet.set(false)).button_style(ButtonStyle::Prominent),
            ]
            .padding(32),
        ),
    }
}

/// The value the control holds, for the readout under it.
fn readout(index: usize, v: Values) -> String {
    match index {
        0..=2 => format!("Pressed {} times", v.presses.get()),
        3 => format!("On: {}", v.on.get()),
        4 => format!("Value: {:.0}", v.level.get()),
        5 => format!("Copies: {}", v.count.get()),
        6 => format!("Selection: {}", v.segment.get()),
        7 => format!("Size: {}", v.size.get()),
        8 | 9 => format!("Last action: {}", v.last.get()),
        10 => format!("Popover shown: {}", v.popover.get()),
        11 => format!("Pressed {} times", v.presses.get()),
        12 => format!("Name: {}", v.name.get()),
        13 => format!("{} characters", v.secret.get().chars().count()),
        14 => format!("{} lines", v.notes.get().lines().count()),
        15 => format!("Tab: {}", v.tab.get()),
        16 => {
            let c = v.color.get();
            format!(
                "Color: #{:02x}{:02x}{:02x}",
                (c.r * 255.0).round() as u8,
                (c.g * 255.0).round() as u8,
                (c.b * 255.0).round() as u8
            )
        }
        17 => String::from("40 rows"),
        19 => format!("Last action: {}", v.last.get()),
        _ => format!("Sheet shown: {}", v.sheet.get()),
    }
}

fn picker(
    label: &'static str,
    lab: State<Lab>,
    options: Vec<&'static str>,
    field: fn(&mut Lab) -> &mut String,
) -> Element {
    let bind = Bind::new(
        move || {
            let mut l = lab.get();
            field(&mut l).clone()
        },
        move |v: String| lab.update(|l| *field(l) = v),
    );
    VStack![alignment: Alignment::Leading, spacing: 4;
        leading(Text(label).font(Font::Caption).foreground(Color::Gray)),
        leading(Picker("", bind, options.into_iter().map(|o| (o.to_string(), o))).picker_style(PickerStyle::Menu)),
    ]
}

/// The list of controls on the left.
fn sidebar(lab: State<Lab>) -> Element {
    let current = lab.get().index;
    let material = lab.get().material;
    // The options first, always in view; the list of controls scrolls under them.
    let options = VStack![alignment: Alignment::Leading, spacing: 4;
        picker("LOOK", lab, LOOKS.to_vec(), |l| &mut l.look),
        picker("BACKGROUND", lab, BACKGROUNDS.to_vec(), |l| &mut l.background),
        picker("TINT", lab, TINTS.iter().map(|t| t.0).collect(), |l| &mut l.tint),
        Toggle(
            "Disabled",
            Bind::new(move || lab.get().disabled, move |v| lab.update(|l| l.disabled = v)),
        ),
    ];
    let row_bg = |selected: bool| {
        if selected {
            Color::Gray.opacity(0.25)
        } else {
            Color::Clear
        }
    };
    let mut rows: Vec<Element> = vec![
        leading(Text("Material").font_weight(if material {
            Weight::SemiBold
        } else {
            Weight::Regular
        }))
        .padding_hv(10.0, 5.0)
        .background_shape(row_bg(material), Shape::RoundedRectangle(CornerRadii::all(8.0)))
        .on_tap(move || lab.update(|l| l.material = true)),
    ];
    for (i, s) in SPECIMENS.iter().enumerate() {
        let selected = i == current && !material;
        let row = leading(
            Text(format!("{}. {}", i + 1, s.name))
                .font(Font::Body)
                .font_weight(if selected {
                    Weight::SemiBold
                } else {
                    Weight::Regular
                }),
        )
        .padding_hv(10.0, 5.0)
        .background_shape(
            if selected {
                Color::Gray.opacity(0.25)
            } else {
                Color::Clear
            },
            Shape::RoundedRectangle(CornerRadii::all(8.0)),
        )
        .on_tap(move || {
            lab.update(|l| {
                l.index = i;
                l.material = false;
            })
        });
        rows.push(row);
    }
    VStack![alignment: Alignment::Leading, spacing: 8;
        options,
        Divider(),
        leading(Text("CONTROLS").font(Font::Caption).foreground(Color::Gray)),
        ScrollView![stack(Axis::Vertical, Some(2.0), rows)],
    ]
    .padding(12)
    .control_style(ControlStyle::Classic)
}

/// The top bar: previous, next, and the options in use.
fn options(lab: State<Lab>) -> Element {
    let l = lab.get();
    let n = SPECIMENS.len();
    let choose = |options: Vec<&'static str>, field: fn(&mut Lab) -> &mut String| {
        let bind = Bind::new(
            move || {
                let mut l = lab.get();
                field(&mut l).clone()
            },
            move |v: String| lab.update(|l| *field(l) = v),
        );
        Picker("", bind, options.into_iter().map(|o| (o.to_string(), o)))
    };
    let mut bar = vec![
        Button("Previous", move || {
            lab.update(|l| l.index = (l.index + n - 1) % n)
        }),
        Button("Next", move || lab.update(|l| l.index = (l.index + 1) % n)),
        Text(format!("{} / {}", l.index + 1, n)).foreground(Color::Gray),
        Spacer(),
        choose(VIEWS.to_vec(), |l| &mut l.view),
    ];
    match l.view.as_str() {
        "Large" => bar.push(choose(ZOOMS.to_vec(), |l| &mut l.zoom)),
        // Eight scenes do not fit side by side next to the inspector: a menu.
        "In context" => {
            bar.push(choose(crate::scenes::SCENES.to_vec(), |l| &mut l.scene).picker_style(PickerStyle::Menu))
        }
        _ => {}
    }
    stack(Axis::Horizontal, Some(14.0), bar)
        .padding(14)
        .control_style(ControlStyle::Classic)
}

/// The stage: the control on the chosen background, in one look or both.
fn stage(lab: State<Lab>, v: Values, tuning: State<ControlTuning>) -> Element {
    let l = lab.get();
    let dark = l.background != "Light";
    let ink = if dark {
        Color::hex(0xf2eff6)
    } else {
        Color::hex(0x1b1a20)
    };
    let background: Element = match l.background.as_str() {
        "Color" => ZStack![
            Rectangle().fill(
                LinearGradient::new([Color::hex(0x2a1b5c), Color::hex(0x0f5f6e), Color::hex(0x7a2a4f)])
                    .from(UnitPoint::TOP_LEADING)
                    .to(UnitPoint::BOTTOM_TRAILING)
            ),
            Circle()
                .fill(Color::hex(0xff8a3d))
                .frame(200, 200)
                .offset(-160.0, 60.0),
            Circle()
                .fill(Color::hex(0x3dd6ff))
                .frame(150, 150)
                .offset(180.0, -90.0),
        ],
        "Light" => Rectangle().fill(Color::hex(0xe9e9ee)),
        _ => Rectangle().fill(Color::hex(0x18191e)),
    };
    let tint = TINTS.iter().find(|t| t.0 == l.tint).map(|t| t.1).unwrap_or(0);
    let tuned = tuning.get();
    let disabled = l.disabled;
    let dress = move |e: Element, style: ControlStyle| {
        let mut e = e
            .disabled(disabled)
            .control_style(style)
            .control_tuning(tuned.clone());
        if tint != 0 {
            e = e.tint(Color::hex(tint));
        }
        e
    };
    let zoom = if l.zoom == "×3" { 3.0 } else { 2.0 };
    let look = |style: ControlStyle, title: &'static str| {
        let body = match l.view.as_str() {
            "In context" => crate::scenes::scene(&l.scene, v, ink),
            "Large" => {
                // Use the control at its size; the magnified copy shows the same values (it takes no
                // clicks: the drawing is scaled, not the layout).
                let big = specimen(l.index, v);
                VStack![spacing: 18;
                    specimen(l.index, v),
                    Text(format!("{}  (use the control above)", l.zoom))
                        .font(Font::Caption)
                        .foreground(ink.opacity(0.5)),
                    big.scale_effect(zoom).allows_hit_testing(false).frame_height(80.0 * zoom),
                ]
            }
            _ => specimen(l.index, v),
        };
        let width = if l.view == "Normal" { 300.0 } else { 440.0 };
        VStack![spacing: 18;
            Text(title).font(Font::Caption).foreground(ink.opacity(0.6)),
            dress(body, style),
        ]
        .frame_width(width)
    };
    let looks: Element = match l.look.as_str() {
        "Classic" => look(ControlStyle::Classic, "CLASSIC"),
        "Both" => HStack![spacing: 24;
            look(ControlStyle::AbstractWaves, "ABSTRACT WAVES"),
            look(ControlStyle::Classic, "CLASSIC"),
        ],
        _ => look(ControlStyle::AbstractWaves, "ABSTRACT WAVES"),
    };
    let s = &SPECIMENS[l.index];
    ZStack![
        background,
        VStack![spacing: 22;
            Text(s.name).font(Font::Title).foreground(ink),
            Text(s.about)
                .font(Font::Footnote)
                .foreground(ink.opacity(0.7))
                .frame_width(560),
            Spacer().frame_height(10),
            looks,
            Text(readout(l.index, v)).font(Font::Footnote).foreground(ink.opacity(0.6)),
        ]
        .padding(24),
    ]
    .preferred_color_scheme(Some(if dark {
        ColorScheme::Dark
    } else {
        ColorScheme::Light
    }))
}

/// What to check on the current control.
fn checklist(lab: State<Lab>) -> Element {
    let s = &SPECIMENS[lab.get().index];
    let mut rows: Vec<Element> = vec![leading(
        Text("WHAT TO CHECK").font(Font::Caption).foreground(Color::Gray),
    )];
    for (i, c) in s.checks.iter().enumerate() {
        rows.push(leading(Text(format!("{}.  {c}", i + 1)).font(Font::Footnote)));
    }
    stack(Axis::Vertical, Some(5.0), rows).padding(14)
}

/// The studio, opened on `start`: the list on the left, the stage (or the material's preview) in the
/// middle, the inspector (the control's tuning, or the material's settings) on the right.
pub fn lab_with(start: Lab) -> impl View {
    let lab = State::new(start);
    let tuning = State::new(ControlTuning::default());
    let status = State::new(String::from("Veka's values. Copy gives the tuning as JSON."));
    let settings = State::new(crate::settings::Settings::default());
    let material_status = State::new(String::from("Veka defaults. V6.0 loads the Flow 6.0 prototype."));
    let open = State::new(true);
    let dragging = State::new(false);
    let values = Values {
        on: State::new(true),
        level: State::new(40.0),
        count: State::new(3),
        segment: State::new(String::from("Week")),
        size: State::new(String::from("Medium")),
        presses: State::new(0),
        last: State::new(String::from("none")),
        popover: State::new(false),
        name: State::new(String::new()),
        secret: State::new(String::new()),
        notes: State::new(String::from("Notes on\nseveral lines")),
        tab: State::new(0),
        color: State::new(Color::hex(0x12b4ff)),
        sheet: State::new(false),
    };
    component(move || {
        let l = lab.get();
        if l.material {
            return HStack![spacing: 0;
                sidebar(lab).frame_width(220),
                Divider(),
                VStack![Spacer(), crate::studio::preview(settings, open, dragging), Spacer()].padding(20),
                Divider(),
                crate::studio::inspector(settings, material_status).frame_width(400),
            ];
        }
        let kind = SPECIMENS[l.index].kind;
        HStack![spacing: 0;
            sidebar(lab).frame_width(220),
            Divider(),
            VStack![spacing: 0;
                options(lab),
                Divider(),
                stage(lab, values, tuning),
                Divider(),
                checklist(lab).frame_height(150),
            ],
            Divider(),
            crate::tuning::inspector(
                kind,
                tuning,
                status,
                std::rc::Rc::new(move |i| lab.update(|l| l.index = i)),
            )
                .control_style(ControlStyle::Classic)
                .frame_width(320),
        ]
    })
}
