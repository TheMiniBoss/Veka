//! Anima: a card on a spring, a list with transitions, an animated color, the gallery of curves, a dot with a
//! linked geometry and a pulse as a timeline. `cargo run --example anima`

use veka::prelude::*;

pub fn card() -> impl View {
    let open = State::new(false);
    let o = open.get();
    VStack![spacing: 8;
        RoundedRectangle(if o { 24 } else { 12 })
            .fill(if o {
                Paint::from(LinearGradient::new([Token::Indigo, Token::Pink]).from(UnitPoint::TOP_LEADING).to(UnitPoint::BOTTOM_TRAILING))
            } else {
                Paint::from(LinearGradient::new([Token::Blue, Token::Teal]).from(UnitPoint::TOP_LEADING).to(UnitPoint::BOTTOM_TRAILING))
            })
            .frame(if o { 300 } else { 140 }, if o { 120 } else { 64 })
            .on_tap(move || with_animation(Animation::bouncy(), || open.update(|v| *v = !*v))),
        Text("Tap the card (\"bouncy\" spring)")
            .font(Font::Footnote)
            .opacity(if o { 0.4 } else { 1.0 })
            .animation(Animation::ease_in_out(0.25), o),
    ]
}

pub fn list() -> impl View {
    let next_id = State::new(4u32);
    let ids = State::new(vec![1u32, 2, 3]);
    let rows: Vec<Element> = ids
        .get()
        .iter()
        .map(|&i| {
            HStack![spacing: 8;
                Circle().fill(Token::Accent).frame(10, 10),
                Text(format!("Item {i}")),
            ]
            .padding_hv(12.0, 6.0)
            .background_shape(Token::Fill, Shape::Capsule)
            .id(i as i64)
            .transition(Transition::asymmetric(
                // Comes down a little as it appears (rows are added at the head, under the buttons), goes
                // away by shrinking.
                Transition::offset(0.0, -12.0)
                    .combined(Transition::scale(0.9))
                    .combined(Transition::opacity()),
                Transition::scale(0.8).combined(Transition::opacity()),
            ))
        })
        .collect();
    VStack![spacing: 8;
        HStack![spacing: 8;
            Button("Add", move || {
                with_animation(Animation::snappy(), || {
                    let i = next_id.get();
                    next_id.set(i + 1);
                    ids.update(|v| v.insert(0, i));
                })
            }),
            Button("Remove", move || with_animation(Animation::smooth(), || ids.update(|v| { v.pop(); }))),
        ],
        veka::ui::views::stack(Axis::Vertical, Some(6.0), rows),
    ]
}

pub fn color() -> impl View {
    let warm = State::new(false);
    let c = warm.get();
    HStack![spacing: 12;
        Button(if c { "Cold" } else { "Warm" }, move || {
            with_animation(Animation::ease_in_out(0.6), || warm.update(|v| *v = !*v))
        })
        .tint(if c { Color::hex(0xFF6A00) } else { Color::hex(0x0A84FF) }),
        Circle()
            .fill(if c { Color::hex(0xFF2D55) } else { Color::hex(0x00C7BE) })
            .frame(36, 36)
            .scale_effect(if c { 1.2 } else { 1.0 })
            .rotation_effect(if c { 90.0 } else { 0.0 }),
        Text("Colors in Oklab").font(Font::Footnote).grayscale(if c { 0.0 } else { 1.0 }),
    ]
}

pub fn gallery() -> impl View {
    let right = State::new(false);
    let d = right.get();
    let curves = [
        ("Linear", Animation::linear(1.0)),
        ("Ease in-out", Animation::ease_in_out(1.0)),
        ("Circ. out", Animation::circ_ease_out(1.0)),
        ("Bézier", Animation::timing_curve(0.3, 1.6, 0.6, 1.0, 1.0)),
        ("Spring", Animation::bouncy()),
    ];
    let rows: Vec<Element> = curves
        .into_iter()
        .map(|(name, spec)| {
            HStack![spacing: 12;
                Text(name).font(Font::Footnote).frame_width(80),
                ZStack![
                    Capsule().fill(Token::Fill).frame(240, 4),
                    Circle().fill(Token::Accent).frame(16, 16).offset(if d { 112.0 } else { -112.0 }, 0.0),
                ]
                .animation(spec, d),
            ]
        })
        .collect();
    VStack![spacing: 6;
        Button("Play the curves", move || right.update(|v| *v = !*v)),
        veka::ui::views::stack(Axis::Vertical, Some(6.0), rows),
    ]
}

pub fn geometry() -> impl View {
    let right = State::new(false);
    let d = right.get();
    let dot = Circle()
        .fill(Token::Orange)
        .frame(if d { 44 } else { 20 }, if d { 44 } else { 20 })
        .matched_geometry_effect("dot")
        .id(if d { 2 } else { 1 });
    let rail = Capsule().fill(Token::Fill).frame(180, 6).id(0);
    let row = if d { vec![rail, dot] } else { vec![dot, rail] };
    VStack![spacing: 8;
        Button("Move", move || {
            with_animation(Animation::spring(0.45, 0.75), || right.toggle())
        }),
        veka::ui::views::stack(Axis::Horizontal, Some(12.0), row),
    ]
}

pub fn pulse() -> impl View {
    let beats = State::new(0u32);
    let tl = TimelineState::playing(
        Timeline::new()
            .track(
                "scale",
                [
                    Keyframe::new(0.0, 1.0).curve(Curve::EaseOut),
                    Keyframe::new(0.15, 1.35),
                    Keyframe::new(0.5, 1.0).curve(Curve::Linear),
                ],
            )
            .track(
                "opacity",
                [
                    Keyframe::new(0.0, 0.6).curve(Curve::EaseOut),
                    Keyframe::new(0.15, 1.0),
                    Keyframe::new(0.9, 0.6),
                ],
            )
            .event(0.15, "beat")
            .length(0.9)
            .looping(true),
    );
    tl.on_event(move |_| {
        let mut b = beats;
        b += 1;
    });
    HStack![spacing: 12;
        Button(if tl.is_playing() { "Pause" } else { "Play" }, move || {
            if tl.is_playing() { tl.pause() } else { tl.play() }
        }),
        Circle()
            .fill(Token::Pink)
            .frame(28, 28)
            .scale_effect(tl.value("scale"))
            .opacity(tl.value("opacity"))
            .frame(44, 44),
        Text(format!("Beats: {beats}")).font(Font::Footnote),
    ]
}

pub fn view() -> impl View {
    let background = Rectangle().fill(Token::WindowBackground);
    let content = HStack![spacing: 32;
        VStack![spacing: 24;
            Text("Anima").font(Font::LargeTitle),
            component(card),
            component(color),
            component(gallery),
            component(geometry),
            component(pulse),
        ],
        component(list),
    ]
    .padding(24);
    ZStack![background, content]
}

fn main() {
    let window = Window::new("Anima").size(Size::new(860.0, 720.0));
    if let Err(e) = App::new().window_with(window, view).run() {
        eprintln!("Veka: {e}");
        std::process::exit(1);
    }
}
