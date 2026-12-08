//! The views of the Abstract Waves Studio: the preview and the inspector.

use crate::settings::{ACTIVATIONS, KNOBS, Settings, THEMES, parse_hex};
use veka::prelude::*;
use veka::ui::{BackdropQuality, set_clipboard_text};

fn rounded(r: f32) -> Shape {
    Shape::RoundedRectangle(CornerRadii::all(r))
}

/// Leading-aligned in its own width.
fn leading(e: Element) -> Element {
    HStack![spacing: 0; e, Spacer()]
}

/// The preview: a sidebar, a bell, rows, and the "Controls" panel fused with its orb, as in the prototype.
fn preview(settings: State<Settings>, open: State<bool>, dragging: State<bool>) -> Element {
    let s = &settings.get();
    let is_open = open.get();
    let light = s.theme == "light";
    let ink = if light {
        Color::hex(0x1b1a20)
    } else {
        Color::hex(0xf2eff6)
    };
    let muted = Color::hex(0x9c99a6);
    let background: Element = match s.theme.as_str() {
        "color" => ZStack![
            Rectangle().fill(
                LinearGradient::new([Color::hex(0x2a1b5c), Color::hex(0x0f5f6e), Color::hex(0x7a2a4f)])
                    .from(UnitPoint::TOP_LEADING)
                    .to(UnitPoint::BOTTOM_TRAILING)
            ),
            Circle()
                .fill(Color::hex(0xff8a3d))
                .frame(220, 220)
                .offset(-220.0, 140.0),
            Circle()
                .fill(Color::hex(0x3dd6ff))
                .frame(160, 160)
                .offset(240.0, -150.0),
        ],
        "light" => Rectangle().fill(Color::hex(0xe9e9ee)),
        _ => Rectangle().fill(Color::hex(0x18191e)),
    };
    let row = |name: &'static str| {
        ZStack![
            RoundedRectangle(9).fill(muted).opacity(0.10),
            HStack![Text(name), Spacer(), Text("···")].padding_hv(12.0, 0.0),
        ]
        .frame_height(43)
    };
    let bars = stack(
        Axis::Horizontal,
        Some(3.0),
        (0..40)
            .map(|i| Capsule().fill(muted).frame(1, 60 + (i % 7) * 6))
            .collect(),
    );
    let content = VStack![spacing: 0;
        HStack![spacing: 8;
            Text("Flow Studio").font(Font::Headline),
            Spacer(),
            Text("ABSTRACT WAVES").font(Font::Caption).foreground(muted),
            Text("!").frame(37, 37).material(s.waves(0.83).shape(rounded(15.0))),
        ]
        .padding_hv(15.0, 12.0),
        HStack![spacing: 0;
            VStack![alignment: Alignment::Leading, spacing: 6;
                Text("WORKSPACE").font(Font::Caption).foreground(muted),
                leading(Text("Home")).padding_hv(12.0, 0.0).frame(121, 37)
                    .material(s.waves(0.44).shape(rounded(10.0))),
                leading(Text("Projects")).padding_hv(12.0, 0.0).frame(121, 37),
                leading(Text("Materials")).padding_hv(12.0, 0.0).frame(121, 37),
                Spacer(),
            ]
            .padding(9)
            .frame_width(139),
            VStack![alignment: Alignment::Leading, spacing: 6;
                Text("Overview").font(Font::LargeTitle),
                Text("Tweak the matter on the right.").font(Font::Footnote).foreground(muted),
                ZStack![RoundedRectangle(12).fill(muted).opacity(0.12), bars].frame_height(101),
                Text("RECENT").font(Font::Caption).foreground(muted),
                row("Abstract Waves"),
                row("Spectral Glass"),
                row("Fluid Motion"),
                Spacer(),
            ]
            .padding(10),
        ],
    ]
    .foreground(ink);

    // The slider: matter over the panel (multilayer refraction), or a plain slider.
    // The slider of the preview is the amplitude, as in the prototype.
    let value = s.get("amplitude");
    let amp = KNOBS.iter().position(|k| k.key == "amplitude").unwrap_or(0);
    let amplitude = Bind::new(
        move || settings.get().values[amp],
        move |v: f64| settings.update(|s| s.values[amp] = v),
    );
    let held = dragging.get();
    let spring = s.spring();
    let slider: Element = if s.multilayer {
        let track = Text("")
            .frame(234, 9)
            .material(s.waves(0.5).shape(Shape::Capsule));
        let thumb = Text("")
            .frame(if held { 52 } else { 38 }, if held { 39 } else { 33 })
            .material(s.waves(0.6).magnification(1.0).shape(Shape::Capsule))
            .offset((value.clamp(0.0, 100.0) as f32 / 100.0 - 0.5) * 234.0, 0.0);
        let spring_end = spring.clone();
        ZStack![track, thumb].frame(242, 43).gesture(
            DragGesture::new()
                .minimum_distance(0.0)
                .on_changed(move |v| {
                    with_animation(spring.clone(), || dragging.set(true));
                    (amplitude.set)(((v.location.x as f64 - 4.0) / 234.0 * 100.0).clamp(0.0, 100.0));
                })
                .on_ended(move |_| with_animation(spring_end.clone(), || dragging.set(false))),
        )
    } else {
        Slider(amplitude, 0.0..=100.0)
    };
    let panel_spring = s.spring();
    let panel = VStack![alignment: Alignment::Leading, spacing: 12;
        Text(if is_open { "Controls  −" } else { "Controls  +" })
            .font(Font::Headline)
            .on_tap(move || with_animation(panel_spring.clone(), || open.toggle())),
        if is_open {
            VStack![alignment: Alignment::Leading, spacing: 12;
                Text("SPECTRAL MATERIAL").font(Font::Caption).foreground(muted),
                Text(format!("Amplitude {}%", value.round())),
                slider,
            ]
        } else {
            Spacer().frame(0, 0)
        },
        Spacer(),
    ]
    .padding(15)
    .frame(if is_open { 272 } else { 172 }, if is_open { 160 } else { 50 })
    .material(s.waves(if is_open { 0.68 } else { 1.0 }).shape(rounded(24.0)));
    let orb = Text("+")
        .frame(44, 44)
        .material(s.waves(1.0).shape(Shape::Circle));
    let group = HStack![spacing: if is_open { -12.0 } else { 10.0 }; panel, orb]
        .material_group(s.get("fusion") as f32, s.waves(if is_open { 0.68 } else { 1.0 }))
        .foreground(ink);
    ZStack![
        background,
        content,
        HStack![spacing: 0;
            Spacer().frame_width(139),
            VStack![Spacer(), group].padding_hv(0.0, 49.0),
        ],
    ]
    .backdrop_quality(if s.high_quality {
        BackdropQuality::High
    } else {
        BackdropQuality::Low
    })
    .preferred_color_scheme(Some(if light {
        ColorScheme::Light
    } else {
        ColorScheme::Dark
    }))
    .frame(760, 565)
}

/// A row of the inspector: name, slider, value.
fn knob(settings: State<Settings>, i: usize) -> Element {
    let k = &KNOBS[i];
    let value = settings.get().values[i];
    let bind = Bind::new(
        move || settings.get().values[i],
        move |v: f64| settings.update(|s| s.values[i] = v),
    );
    HStack![spacing: 8;
        leading(Text(k.key).font(Font::Footnote)).frame_width(118),
        Slider(bind, k.min..=k.max),
        HStack![spacing: 0; Spacer(), Text(format!("{value:.2}")).font(Font::Footnote)].frame_width(52),
    ]
}

/// One of a few choices, as a segmented picker that writes a string of the settings.
fn choice(
    settings: State<Settings>,
    label: &'static str,
    options: &'static [&'static str],
    get: fn(&Settings) -> &String,
    set: fn(&mut Settings, String),
) -> Element {
    let bind = Bind::new(
        move || get(&settings.get()).clone(),
        move |v: String| settings.update(|s| set(s, v)),
    );
    Picker(label, bind, options.iter().map(|o| (o.to_string(), *o)))
}

fn inspector(settings: State<Settings>, status: State<String>) -> Element {
    let s = settings.get();
    let mut rows: Vec<Element> = vec![
        HStack![spacing: 8;
            Button("Copy JSON", move || {
                set_clipboard_text(&settings.get().to_json());
                status.set("Copied to the clipboard.".into());
            }),
            Button("Paste JSON", move || {
                let text = veka::ui::clipboard_text().unwrap_or_default();
                let mut next = settings.get();
                match next.apply_json(&text) {
                    Ok(()) => {
                        settings.set(next);
                        status.set("Loaded from the clipboard.".into());
                    }
                    Err(e) => status.set(format!("Not loaded: {e}")),
                }
            }),
            Button("Reset to V6.0", move || {
                settings.set(Settings::default());
                status.set("Back to the prototype's values.".into());
            }),
        ],
        leading(Text(status.get()).font(Font::Footnote).foreground(Color::Gray)),
    ];
    let mut group = "";
    for (i, k) in KNOBS.iter().enumerate() {
        if k.group != group {
            group = k.group;
            rows.push(leading(
                Text(group.to_uppercase())
                    .font(Font::Caption)
                    .foreground(Color::Gray),
            ));
        }
        rows.push(knob(settings, i));
    }
    rows.push(leading(
        Text("SPECTRUM").font(Font::Caption).foreground(Color::Gray),
    ));
    for c in 0..3 {
        let bind = Bind::new(
            move || parse_hex(&settings.get().colors[c]).unwrap_or(Color::Gray),
            move |v: Color| {
                let hex = format!(
                    "#{:02x}{:02x}{:02x}",
                    (v.r.clamp(0.0, 1.0) * 255.0).round() as u8,
                    (v.g.clamp(0.0, 1.0) * 255.0).round() as u8,
                    (v.b.clamp(0.0, 1.0) * 255.0).round() as u8
                );
                settings.update(|s| s.colors[c] = hex)
            },
        );
        rows.push(
            HStack![
                ColorPicker(["Start", "Middle", "End"][c], bind).supports_opacity(false),
                Spacer(),
                Text(s.colors[c].clone()).font(Font::Footnote),
            ]
            .into(),
        );
    }
    rows.push(choice(
        settings,
        "Activation",
        &ACTIVATIONS,
        |s| &s.activation,
        |s, v| s.activation = v,
    ));
    rows.push(leading(
        Text("RENDER").font(Font::Caption).foreground(Color::Gray),
    ));
    let flag = |label: &'static str, get: fn(&Settings) -> bool, set: fn(&mut Settings, bool)| {
        Toggle(
            label,
            Bind::new(
                move || get(&settings.get()),
                move |v| settings.update(|s| set(s, v)),
            ),
        )
    };
    rows.push(flag("Motion", |s| s.motion, |s, v| s.motion = v));
    rows.push(flag(
        "Multilayer refraction",
        |s| s.multilayer,
        |s, v| s.multilayer = v,
    ));
    rows.push(flag(
        "High quality",
        |s| s.high_quality,
        |s, v| s.high_quality = v,
    ));
    rows.push(choice(
        settings,
        "Preview",
        &THEMES,
        |s| &s.theme,
        |s, v| s.theme = v,
    ));
    ScrollView![stack(Axis::Vertical, Some(6.0), rows).padding(16)]
}

pub fn studio() -> impl View {
    let settings = State::new(Settings::default());
    let status = State::new(String::from("Values of the Flow 6.0 prototype."));
    let open = State::new(true);
    let dragging = State::new(false);
    HStack![spacing: 0;
        VStack![Spacer(), preview(settings, open, dragging), Spacer()].padding(20),
        Divider(),
        inspector(settings, status).frame_width(400),
    ]
}
