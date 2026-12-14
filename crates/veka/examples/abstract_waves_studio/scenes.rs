//! Use cases for the controls, more or less complex: the chosen control is seen among others, as in an app.

use crate::lab::Values;
use veka::prelude::*;
use veka::ui::views::{Alignment2D, ButtonStyle, PickerStyle};

/// The levels of the use cases.
pub const SCENES: [&str; 11] = [
    "Simple",
    "Medium",
    "Complex",
    "Layout",
    "Text",
    "Grid",
    "Data",
    "Controls",
    "Alerts",
    "Navigation",
    "Menus",
];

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
        TextField("Name", v.name),
        TextEditor(v.notes).frame_height(60),
        Picker("", v.segment, ["Day", "Week", "Month"].map(|s| (s.to_string(), s))),
        HStack![spacing: 8; Text("Opacity").foreground(ink), Slider(v.level, 0.0..=100.0)],
        Toggle("Visible", v.on),
        Stepper(format!("Copies: {}", v.count.get()), v.count, 0..=10),
        ColorPicker("Fill", v.color).into_element(),
    ]
    .frame_width(280);
    card(HStack![spacing: 14; list, inspector], ink)
}

/// The layout modifiers around the controls: a badge in an overlay, a view as background, a mask, a
/// title kept on one line, a priority, a position and the drawing order.
fn layout(v: Values, ink: Color) -> Element {
    let badge = Text(format!("{}", v.count.get()))
        .font(Font::Caption)
        .foreground(Color::White)
        .padding_hv(6.0, 2.0)
        .background_shape(Color::hex(0xff3b30), Shape::Capsule)
        .offset(8.0, -8.0);
    let avatar = Rectangle()
        .fill(
            LinearGradient::new([Color::hex(0x6366F1), Color::hex(0x00C2E0)])
                .from(UnitPoint::TOP_LEADING)
                .to(UnitPoint::BOTTOM_TRAILING),
        )
        .frame(56, 56)
        .mask(Circle());
    // Two cards, the first one declared above the second (z 1): the opaque front card hides the
    // middle of the one behind, whose label stays visible in its corner.
    let cards = ZStack![
        Text("In front (z 1)")
            .foreground(Color::White)
            .frame(120, 70)
            .background_shape(
                Color::hex(0x5856D6),
                Shape::RoundedRectangle(CornerRadii::all(12.0))
            )
            .offset(44.0, 34.0)
            .z_index(1.0),
        Text("Behind")
            .foreground(ink)
            .padding(8)
            .frame(120, 70)
            .frame_alignment(Alignment2D::TOP_LEADING)
            .background_shape(ink.opacity(0.18), Shape::RoundedRectangle(CornerRadii::all(12.0))),
    ];
    card(
        VStack![alignment: Alignment::Leading, spacing: 14;
            Text("Layout").font(Font::Title).foreground(ink),
            HStack![spacing: 18;
                Button("Inbox", move || v.count.update(|n| *n += 1)).overlay_aligned(Alignment2D::TOP_TRAILING, badge),
                avatar,
                Text("A title that keeps its line").fixed_size().foreground(ink),
            ],
            HStack![spacing: 8;
                Text("Shrinks first when the window is narrow").foreground(ink),
                Text("Keeps its space").foreground(ink).layout_priority(1.0),
            ]
            .frame_width(320),
            HStack![spacing: 24;
                cards,
                Circle().fill(ink.opacity(0.4)).frame(14, 14).position(14.0, 20.0).frame(80, 40)
                    .background_view(RoundedRectangle(8).stroke(ink.opacity(0.3), 1)),
            ],
            Toggle("Notifications", v.on)
                .frame_width(260)
                .background_view_aligned(Alignment2D::LEADING, Capsule().fill(ink.opacity(0.05)).frame_width(120)),
        ],
        ink,
    )
}

/// Rich text: joined texts, Markdown with a link, symbols in a text, lines, truncation and fitting.
fn text(v: Values, ink: Color) -> Element {
    let long = "A sentence far too long to hold on the single line it is given";
    let last = v.last;
    let opened = v.last.get();
    card(
        VStack![alignment: Alignment::Leading, spacing: 12;
            Text("Text").font(Font::Title),
            Text("Veka draws ")
                + Text("bold").bold()
                + Text(", ")
                + Text("italic").italic()
                + Text(", ")
                + Text("struck").strikethrough()
                + Text(" and ")
                + Text("colored").foreground(Color::hex(0x5856D6))
                + Text(" words."),
            Text(AttributedString::markdown(
                "Markdown: **bold**, *italic*, `code` and [a link](https://veka.dev).",
            ))
            .on_open_url(move |url| last.set(format!("Opened {url}"))),
            Text("Rated ") + Text(SystemImage("star.fill")) + Text(SystemImage("star.fill")) + Text(" by readers"),
            HStack![spacing: 16;
                Text("Dashed").underline_styled(LinePattern::Dash, Some(Color::hex(0xff3b30))),
                Text("Dotted").underline_styled(LinePattern::Dot, None),
                Text("TRACKING").font(Font::Caption).tracking(4.0),
                Text("raised").baseline_offset(6.0).font(Font::Caption),
            ],
            VStack![alignment: Alignment::Leading, spacing: 4;
                Text(long).line_limit(1).truncation_mode(Truncation::Head),
                Text(long).line_limit(1).truncation_mode(Truncation::Middle),
                Text(long).line_limit(1),
            ]
            .frame_width(280),
            HStack![spacing: 16;
                Text("Centered\nlines of other lengths\nwith 12 pt between")
                    .multiline_text_alignment(TextAlignment::Center)
                    .line_spacing(12.0),
                Text("This long line shrinks to fit its box")
                    .line_limit(1)
                    .minimum_scale_factor(0.5)
                    .frame_width(200),
            ],
            Text(if opened.starts_with("Opened") { opened } else { "Click the link above".to_string() })
                .font(Font::Caption)
                .italic(),
        ]
        .foreground(ink),
        ink,
    )
}

/// Tags side by side that go to the next line when the width runs out (a custom `Layout`).
struct Flow;

impl Flow {
    fn rows(s: &mut LayoutSubviews, width: f32) -> Vec<Point> {
        let (mut x, mut y, mut line) = (0.0f32, 0.0f32, 0.0f32);
        let mut out = Vec::new();
        for i in 0..s.len() {
            let v = s.size_that_fits(i, Proposal::new(None, None));
            if x > 0.0 && x + v.width > width {
                (x, y, line) = (0.0, y + line + 6.0, 0.0);
            }
            out.push(Point::new(x, y));
            x += v.width + 6.0;
            line = line.max(v.height);
        }
        out
    }
}

impl Layout for Flow {
    type Cache = ();

    fn size_that_fits(&self, p: Proposal, s: &mut LayoutSubviews, _: &mut ()) -> Size {
        let mut size = Size::ZERO;
        for (i, at) in Self::rows(s, p.width.unwrap_or(f32::INFINITY))
            .into_iter()
            .enumerate()
        {
            let v = s.size_that_fits(i, Proposal::new(None, None));
            size = Size::new(size.width.max(at.x + v.width), size.height.max(at.y + v.height));
        }
        size
    }

    fn place_subviews(&self, b: Rect, _: Proposal, s: &mut LayoutSubviews, _: &mut ()) {
        for (i, at) in Self::rows(s, b.width()).into_iter().enumerate() {
            let p = Point::new(b.x() + at.x, b.y() + at.y);
            s.place(i, p, Alignment2D::TOP_LEADING, Proposal::new(None, None));
        }
    }
}

/// Grids, text baselines, alignment guides, a geometry reader and layouts chosen at run time.
fn grid(v: Values, ink: Color) -> Element {
    let row = |label: &str, value: Element| {
        GridRow(vec![
            Text(label.to_string())
                .foreground(ink.opacity(0.6))
                .grid_column_alignment(Alignment::Trailing),
            value,
        ])
    };
    let tag = |t: &str| {
        Text(t.to_string())
            .font(Font::Caption)
            .padding_hv(8, 3)
            .background_shape(ink.opacity(0.08), Shape::Capsule)
    };
    let side = v.on.get();
    let layout = if side {
        AnyLayout::hstack(Alignment::Center, Some(8.0))
    } else {
        AnyLayout::vstack(Alignment::Leading, Some(4.0))
    };
    card(
        VStack![alignment: Alignment::Leading, spacing: 14;
            Text("Grid").font(Font::Title),
            GridWith(Alignment2D::LEADING, 12.0, 8.0, vec![
                row("Name", TextField("Name", v.name).frame_width(200)),
                row("Volume", Slider(v.level, 0.0..=1.0).frame_width(200)),
                Divider().grid_cell_unsized_axes(UnsizedAxes::HORIZONTAL),
                row("Side by side", Toggle("", v.on)),
            ]),
            HStack![alignment: Alignment::FirstTextBaseline, spacing: 8;
                Text("Small").font(Font::Caption),
                Text("Large").font(Font::LargeTitle),
                Text("on one baseline").font(Font::Body),
            ],
            VStack![alignment: Alignment::Leading, spacing: 4;
                Text("Leading edge of the stack"),
                Text("Hangs a quarter of its width left").horizontal_alignment_guide(Alignment::Leading, |d| d.width * 0.25),
            ],
            GeometryReader(move |proxy| {
                let w = proxy.size().width;
                HStack![spacing: 8;
                    Capsule().fill(ink.opacity(0.3)).frame(w * 0.5, 8),
                    Text(format!("{w:.0} pt wide")).font(Font::Caption),
                ]
            })
            .frame_width(360)
            .frame_height(20),
            layout.view(vec![tag("Rust"), tag("SwiftUI"), tag("Layouts")]),
            Flow.view(["Grid", "GridRow", "Baselines", "Guides", "GeometryReader", "AnyLayout", "Layout"]
                .into_iter()
                .map(tag)
                .collect())
                ,
        ]
        .foreground(ink),
        ink,
    )
}

/// The model shared by the views of the "Data" scene.
#[derive(Clone)]
struct Doc {
    title: String,
    pages: u32,
}

/// Rows are tighter in a compact subtree (a custom environment value).
struct Compact;

impl EnvironmentKey for Compact {
    type Value = bool;
    fn default_value() -> bool {
        false
    }
}

/// The number of items of a subtree, given by each item (a preference).
struct ItemCount;

impl PreferenceKey for ItemCount {
    type Value = u32;
    fn default_value() -> u32 {
        0
    }
    fn reduce(value: &mut u32, next: u32) {
        *value += next;
    }
}

/// A row that reads the model (or nothing, `read` `None`) and says how many times it was evaluated.
fn reader(label: &'static str, read: Option<fn(&Doc) -> String>, ink: Color) -> Element {
    component(move || {
        let runs = State::new_with(|| std::rc::Rc::new(std::cell::Cell::new(0u32)));
        let runs = runs.get();
        runs.set(runs.get() + 1);
        let value = match (read, Environment::object::<Doc>()) {
            (Some(read), Some(d)) => d.with(read),
            (Some(_), None) => "?".to_string(),
            (None, _) => "does not read the model".to_string(),
        };
        let pad = if Environment::get::<Compact>() { 2 } else { 8 };
        HStack![spacing: 8;
            Text(label).foreground(ink.opacity(0.6)),
            Text(value),
            Spacer(),
            Text(format!("evaluated {}×", runs.get())).font(Font::Caption).foreground(ink.opacity(0.5)),
        ]
        .padding_hv(10, pad)
        .background_shape(ink.opacity(0.06), Shape::RoundedRectangle(CornerRadii::all(8.0)))
    })
}

/// Shared data: a model read by two views (only the one that reads a change is evaluated again), a
/// custom environment value and a preference given by the items of a list.
fn data(v: Values, ink: Color) -> Element {
    let compact = v.on.get();
    card(
        component(move || {
            let doc = State::new_with(|| {
                Shared::new(Doc {
                    title: "Notes".into(),
                    pages: 1,
                })
            })
            .get();
            let (d1, d2) = (doc.clone(), doc.clone());
            let item = |name: &str| {
                Text(name.to_string())
                    .font(Font::Caption)
                    .padding_hv(8, 3)
                    .background_shape(ink.opacity(0.08), Shape::Capsule)
                    .preference::<ItemCount>(1)
            };
            VStack![alignment: Alignment::Leading, spacing: 12;
                Text("Data").font(Font::Title),
                VStack![alignment: Alignment::Leading, spacing: 6;
                    reader("Title", Some(|d| d.title.clone()), ink),
                    reader("Pages", Some(|d| d.pages.to_string()), ink),
                    reader("Other", None, ink),
                ]
                .environment_object(doc)
                .environment::<Compact>(compact)
                .frame_width(320),
                HStack![spacing: 10;
                    Button("Add a page", move || d1.update(|d| d.pages += 1)),
                    Button("Rename", move || d2.update(|d| d.title = if d.title == "Notes" { "Plan".into() } else { "Notes".into() })),
                ],
                Toggle("Compact rows", v.on).frame_width(320),
                HStack![spacing: 6; item("Rust"), item("C"), item(".vk"), Spacer()]
                    .frame_width(320)
                    .overlay_preference_value::<ItemCount>(|n| {
                        HStack![Spacer(), Text(format!("{n} items, counted by a preference")).font(Font::Caption)]
                    }),
            ]
            .foreground(ink)
        }),
        ink,
    )
}

/// The controls of lot 5: a form with its label column (or in groups), a date picker, a progress bar, a
/// gauge, a link and labels.
fn controls(v: Values, ink: Color) -> Element {
    let grouped = v.on.get();
    let level = (v.level.get() / 100.0).clamp(0.0, 1.0);
    card(
        component(move || {
            let day = State::new(DateTime::parse("2026-12-12 09:30").expect("a date"));
            let copies = State::new(2i64);
            let form = Form(vec![
                Toggle("Grouped form", v.on),
                FormSection(
                    "Print",
                    vec![
                        Stepper("Copies", copies, 1..=9),
                        DatePicker("Start", day).into_element(),
                        DatePicker("Day", day)
                            .displayed_components(DatePickerComponents::DATE)
                            .into_element()
                            .date_picker_style(DatePickerStyle::Graphical),
                    ],
                ),
                LabeledContent("Version", Text(env!("CARGO_PKG_VERSION"))),
            ])
            .form_style(if grouped {
                FormStyle::Grouped
            } else {
                FormStyle::Columns
            });
            VStack![alignment: Alignment::Leading, spacing: 12;
                Text("Controls").font(Font::Title),
                form.frame_width(360),
                ProgressViewWith(Text("Copying"), Some(level), 1.0).frame_width(360),
                HStack![spacing: 16;
                    ProgressView(),
                    Gauge(level, 0.0..=1.0)
                        .gauge_style(GaugeStyle::AccessoryCircular),
                    VStack![alignment: Alignment::Leading, spacing: 6;
                        Label("Wi-Fi", "wifi"),
                        Label("Wi-Fi", "wifi").label_style(LabelStyle::IconOnly),
                        Link("Veka on GitHub", "https://github.com/TheMiniBoss/Veka"),
                    ],
                ],
            ]
            .foreground(ink)
        }),
        ink,
    )
}

/// The alerts of lot 6: a list of files, a destructive button that asks to confirm, an alert that
/// tells what happened.
fn alerts(ink: Color) -> Element {
    card(
        component(move || {
            let files = State::new(vec![
                "Notes.vk".to_owned(),
                "Waves.png".to_owned(),
                "Plan.md".to_owned(),
            ]);
            let asking = State::new(false);
            let told = State::new(false);
            let last = State::new(String::from("Nothing deleted yet"));
            let mut rows: Vec<Element> = files
                .get()
                .into_iter()
                .map(|f| Label(f, "doc").into_element())
                .collect();
            if rows.is_empty() {
                rows.push(Text("No files").foreground(ink.opacity(0.6)));
            }
            let delete = AlertAction::destructive("Delete all", move || {
                let n = files.get().len();
                files.set(Vec::new());
                last.set(format!("{n} files deleted"));
                told.set(true);
            });
            VStack![alignment: Alignment::Leading, spacing: 12;
                Text("Alerts").font(Font::Title),
                stack_aligned(Axis::Vertical, Alignment::Leading, Some(6.0), rows),
                Text(last.get()).font(Font::Callout),
                HStack![spacing: 10;
                    Button("Delete all…", move || asking.set(true)).role(ButtonRole::Destructive),
                    Button("Restore", move || {
                        files.set(vec!["Notes.vk".to_owned(), "Waves.png".to_owned(), "Plan.md".to_owned()]);
                        last.set("Files restored".into());
                    }),
                    Button("About", move || told.set(true)),
                ],
            ]
            .foreground(ink)
            .confirmation_dialog(
                "Delete all files?",
                true,
                asking,
                vec![delete, AlertAction::cancel("Cancel")],
                Some("You can't undo this."),
            )
            .alert("Veka", told, vec![], Some(&last.get()))
        }),
        ink,
    )
}

/// The navigation of lot 7: a sidebar of folders, a stack of pages in the detail with its links, its title
/// and its back button, a search field in the toolbar.
fn navigation(ink: Color) -> Element {
    const FOLDERS: [(&str, &[&str]); 3] = [
        ("Projects", &["Veka.vk", "Waves.png", "Plan.md"]),
        ("Notes", &["Ideas.md", "Lot 7.md"]),
        ("Archive", &["2025.zip"]),
    ];
    card(
        VStack![alignment: Alignment::Leading, spacing: 12;
            Text("Navigation").font(Font::Title).foreground(ink),
            component(move || {
                let folder = State::new(Some(Key::from("Projects")));
                let query = State::new(String::new());
                let rows = ForEach::from_fn(FOLDERS.len(), |i| {
                    Label(FOLDERS[i].0, "folder").into_element().id(FOLDERS[i].0)
                });
                let sidebar = List![selection: folder; rows];
                let chosen = match folder.get() {
                    Some(Key::Str(s)) => s.to_string(),
                    _ => "Projects".to_string(),
                };
                let files: Vec<Element> = FOLDERS
                    .iter()
                    .find(|(name, _)| *name == chosen)
                    .map_or(&[][..], |(_, f)| *f)
                    .iter()
                    .filter(|f| query.get().is_empty() || f.to_lowercase().contains(&query.get().to_lowercase()))
                    .map(|f| NavigationLinkWith(Label(*f, "doc"), f.to_string()))
                    .collect();
                let page = VStack![alignment: Alignment::Leading, spacing: 10;
                    stack(Axis::Vertical, Some(10.0), files),
                    Spacer(),
                ]
                .padding(14)
                .navigation_title(chosen.clone())
                .navigation_destination(|file: String| {
                    VStack![spacing: 8;
                        SystemImage("doc").font(Font::LargeTitle),
                        Text(file.clone()).font(Font::Headline),
                        Text("Opened from the sidebar").font(Font::Callout),
                    ]
                    .navigation_title(file)
                });
                NavigationSplitView(sidebar, NavigationStack(page).id(chosen))
                    .into_element()
                    .searchable(query, SearchFieldPlacement::Toolbar, "Search files")
                    .toolbar(vec![ToolbarItem(
                        ToolbarItemPlacement::PrimaryAction,
                        Button("New", || {}),
                    )])
                    .frame(640, 360)
            })
            .foreground(ink),
        ],
        ink,
    )
}

/// The menus of the app of lot 8: `.commands` with a menu of its own and a changed standard menu, drawn by
/// Veka as on Windows (on macOS, the menu bar at the top of the screen shows them too).
fn menus(ink: Color) -> Element {
    card(
        VStack![alignment: Alignment::Leading, spacing: 12;
            Text("App menus").font(Font::Title).foreground(ink),
            component(move || {
                let words = State::new(0);
                let wrap = State::new(true);
                let zoom = State::new(100);
                let bar = HStack![spacing: 6;
                    MenuBarWith(false),
                    Text("Notes").font(Font::Footnote),
                    Spacer(),
                ]
                .padding_hv(6, 4)
                .font(Font::Callout)
                .frame_height(32);
                let body = VStack![alignment: Alignment::Leading, spacing: 8;
                    Text(format!("Words counted: {}", words.get())),
                    Text(if wrap.get() { "Lines wrap" } else { "Lines do not wrap" }).font(Font::Callout),
                    Spacer(),
                ]
                .padding(14)
                .frame_flex(Flex::new().max(f32::INFINITY), Flex::new().max(f32::INFINITY));
                VStack![spacing: 0; bar, Divider(), body]
                    .frame(560, 240)
                    .commands(vec![
                        CommandMenu(
                            "Tools",
                            vec![
                                Button("Count words", move || words.set(words.get() + 1))
                                    .keyboard_shortcut(KeyEquivalent::Character('k'), Modifiers::COMMAND),
                                Toggle("Wrap lines", wrap),
                                Divider(),
                                Picker("Zoom", zoom, [(90, "90 %"), (100, "100 %"), (125, "125 %")]),
                            ],
                        ),
                        CommandGroup(
                            CommandGroupPosition::After,
                            CommandGroupPlacement::NewItem,
                            vec![Button("New Note", || {}).keyboard_shortcut(KeyEquivalent::Character('n'), Modifiers::COMMAND)],
                        ),
                        CommandGroup(
                            CommandGroupPosition::Replacing,
                            CommandGroupPlacement::Help,
                            vec![Button("Notes Guide", || {})],
                        ),
                    ])
            })
            .foreground(ink),
        ],
        ink,
    )
}

/// The use case of `level` (one of [`SCENES`]).
pub fn scene(level: &str, v: Values, ink: Color) -> Element {
    match level {
        "Medium" => medium(v, ink),
        "Complex" => complex(v, ink),
        "Layout" => layout(v, ink),
        "Text" => text(v, ink),
        "Grid" => grid(v, ink),
        "Data" => data(v, ink),
        "Controls" => controls(v, ink),
        "Alerts" => alerts(ink),
        "Navigation" => navigation(ink),
        "Menus" => menus(ink),
        _ => simple(v, ink),
    }
}
