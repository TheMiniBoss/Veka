//! The controls in Abstract Waves (`ControlStyle::AbstractWaves`, the default) and in the classic look.
//!
//! `VEKA_DUMP_DIR=dir` writes the pictures (`dir/*.rgba`, 760 × 420).
//!
//! Without a GPU (nor a software one such as lavapipe or WARP), the tests stop without failing.

use veka::prelude::*;
use veka::ui::{InputEvent, PointerButton};
use veka_graphics::{BackdropEffect, DrawCommand, DrawList};
use veka_render_wgpu::{FrameInfo, Gpu, render_to_rgba};

const W: u32 = 760;
const H: u32 = 420;

fn gpu() -> Option<Gpu> {
    match Gpu::headless() {
        Ok(g) => Some(g),
        Err(e) => {
            eprintln!("no GPU, test skipped: {e:?}");
            None
        }
    }
}

/// Every control of the first set, over a background with colors and text the matter can bend.
fn gallery() -> impl View {
    let on = State::new(true);
    let off = State::new(false);
    let value = State::new(0.6f64);
    let count = State::new(2i64);
    let shape = State::new(1i64);
    let color = State::new("Blue".to_string());
    ZStack![
        HStack![spacing: 0;
            Rectangle().fill(Color::hex(0xff3276)).frame_width(120),
            Rectangle().fill(Color::hex(0x12b4ff)).frame_width(120),
            Rectangle().fill(Color::hex(0x00f0d0)).frame_width(120),
            Spacer(),
        ],
        VStack![spacing: 14;
            HStack![spacing: 12;
                Button("Cancel", || {}),
                Button("Save", || {}).button_style(ButtonStyle::Prominent),
                Button("More", || {}).button_style(ButtonStyle::Plain),
            ],
            Toggle("Show the shapes", on),
            Toggle("Snap to grid", off),
            HStack![spacing: 12; Text("Size"), Slider(value, 0.0..=1.0)],
            Stepper(format!("Count: {}", count.get()), count, 1..=4),
            Picker("Shape", shape, [(0, "Circle"), (1, "Square"), (2, "Capsule")]),
            Picker("Color", color, ["Blue", "Green"].map(|c| (c.to_string(), c)))
                .picker_style(PickerStyle::Menu),
        ]
        .padding(24)
        .frame_width(460),
    ]
}

fn surface(style: ControlStyle, scheme: ColorScheme) -> Surface {
    let mut s = Surface::new(component(gallery));
    s.set_system_appearance(scheme, None);
    s.set_control_style(style);
    s.resize(Size::new(W as f32, H as f32), 1.0);
    s.frame();
    s
}

fn materials(list: &DrawList) -> usize {
    list.commands
        .iter()
        .filter(|c| {
            matches!(
                c,
                DrawCommand::Backdrop {
                    effect: BackdropEffect::Material(_),
                    ..
                }
            )
        })
        .count()
}

fn render(gpu: &Gpu, s: &mut Surface, name: &str) -> Vec<u8> {
    let list = s.frame().clone();
    let img = render_to_rgba(
        gpu,
        &list,
        FrameInfo {
            width: W,
            height: H,
            scale: 1.0,
        },
    );
    if let Ok(dir) = std::env::var("VEKA_DUMP_DIR") {
        std::fs::write(format!("{dir}/{name}.rgba"), &img).expect("write");
    }
    img
}

fn press(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerMoved { position: p });
    s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
}

#[test]
fn at_rest_only_the_buttons_and_pickers_are_matter() {
    let mut s = surface(ControlStyle::AbstractWaves, ColorScheme::Dark);
    // Cancel, Save, the picker's menu button, the segmented picker's bar and its selection: the plain button
    // has no background; toggles, slider and stepper are flat until touched.
    assert_eq!(materials(s.draw_list()), 5);
    let classic = surface(ControlStyle::Classic, ColorScheme::Dark);
    assert_eq!(materials(classic.draw_list()), 0);
    // Reduced transparency: flat tones only.
    s.set_reduce_transparency(true);
    let list = s.frame().clone();
    assert_eq!(materials(&list), 0);
}

#[test]
fn a_held_knob_turns_into_matter_then_back() {
    let mut s = surface(ControlStyle::AbstractWaves, ColorScheme::Dark);
    let slider = s.rects_of("Slider")[0];
    let knob = Point::new(
        slider.x() + 10.0 + (slider.width() - 20.0) * 0.6,
        slider.center().y,
    );
    press(&mut s, knob);
    for i in 1..=30 {
        s.frame_at(veka::foundation::Instant::from_nanos(i * 16_000_000));
    }
    assert_eq!(
        materials(s.draw_list()),
        6,
        "the knob is a lens of matter while held"
    );
    s.handle(InputEvent::PointerUp {
        position: knob,
        button: PointerButton::Primary,
    });
    for i in 31..=90 {
        s.frame_at(veka::foundation::Instant::from_nanos(i * 16_000_000));
    }
    assert_eq!(materials(s.draw_list()), 5, "released, it is a knob again");
}

#[test]
fn the_controls_render_in_both_looks() {
    let Some(gpu) = gpu() else { return };
    for (style, scheme, name) in [
        (ControlStyle::AbstractWaves, ColorScheme::Dark, "waves-dark"),
        (ControlStyle::AbstractWaves, ColorScheme::Light, "waves-light"),
        (ControlStyle::Classic, ColorScheme::Light, "classic-light"),
    ] {
        let mut s = surface(style, scheme);
        let img = render(&gpu, &mut s, name);
        assert_eq!(img.len(), (W * H * 4) as usize);
        // The prominent button is colored: blue dominates somewhere inside it.
        let save = s.rects_of("Button")[1];
        let mut blue = 0;
        for y in (save.y() as u32 + 4)..(save.max_y() as u32 - 4) {
            for x in (save.x() as u32 + 6)..(save.max_x() as u32 - 6) {
                let i = ((y * W + x) * 4) as usize;
                if img[i + 2] as i32 > img[i] as i32 + 40 {
                    blue += 1;
                }
            }
        }
        assert!(blue > 20, "{name}: {blue}");
    }
    // Held: the slider's knob as matter, for the picture.
    let mut s = surface(ControlStyle::AbstractWaves, ColorScheme::Dark);
    let slider = s.rects_of("Slider")[0];
    press(
        &mut s,
        Point::new(
            slider.x() + 10.0 + (slider.width() - 20.0) * 0.6,
            slider.center().y,
        ),
    );
    for i in 1..=30 {
        s.frame_at(veka::foundation::Instant::from_nanos(i * 16_000_000));
    }
    render(&gpu, &mut s, "waves-dark-held");
    // A segment pressed (« Capsule »), light: the selection takes its colors as it leaves (its neutral matter
    // fades into the colored one).
    let mut s = surface(ControlStyle::AbstractWaves, ColorScheme::Light);
    let picker = s.rects_of("Picker")[0];
    press(&mut s, Point::new(picker.max_x() - 30.0, picker.center().y));
    assert_eq!(materials(s.frame()), 6, "the selection takes its colors");
    render(&gpu, &mut s, "waves-light-segment");
    // Light, the slider's knob held: it stays visible.
    let mut s = surface(ControlStyle::AbstractWaves, ColorScheme::Light);
    let slider = s.rects_of("Slider")[0];
    press(
        &mut s,
        Point::new(
            slider.x() + 10.0 + (slider.width() - 20.0) * 0.6,
            slider.center().y,
        ),
    );
    for i in 1..=30 {
        s.frame_at(veka::foundation::Instant::from_nanos(i * 16_000_000));
    }
    render(&gpu, &mut s, "waves-light-held");
}

/// The rectangles of the Abstract Waves surfaces of a frame.
fn matter_rects(list: &DrawList) -> Vec<veka::foundation::Rect> {
    list.commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Backdrop {
                effect: BackdropEffect::Material(_),
                rect,
                ..
            } => Some(*rect),
            _ => None,
        })
        .collect()
}

/// The open menu (the segmented picker has a menu too, never open).
fn open_menu(s: &Surface) -> veka::foundation::Rect {
    s.rects_of("Menu")
        .into_iter()
        .find(|r| r.width() > 0.0)
        .unwrap_or_default()
}

/// The first line of the open menu: the current choice of these tests.
fn chosen_line(s: &Surface) -> veka::foundation::Rect {
    s.rects_of("MenuItem")
        .into_iter()
        .find(|r| r.width() > 0.0)
        .unwrap_or_default()
}

fn at(s: &mut Surface, frame: u64) -> DrawList {
    s.frame_at(veka::foundation::Instant::from_nanos(frame * 16_666_667))
        .clone()
}

fn click_at(s: &mut Surface, p: Point, frame: u64) {
    s.handle(InputEvent::PointerMoved { position: p });
    s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position: p,
        button: PointerButton::Primary,
    });
    at(s, frame);
}

#[test]
fn the_menu_button_morphs_into_its_menu_and_back() {
    let mut s = surface(ControlStyle::AbstractWaves, ColorScheme::Dark);
    let picker = s.rects_of("Picker")[1];
    let button = Point::new(picker.max_x() - 20.0, picker.center().y);
    at(&mut s, 1);
    click_at(&mut s, button, 2);
    let menu = open_menu(&s);
    assert!(menu.width() > 0.0, "open at once: its rows take clicks");
    assert!(
        (chosen_line(&s).center().y - picker.center().y).abs() < 0.5,
        "its choice over its button: {menu:?} {picker:?}"
    );
    // A few frames in: one surface between the button and the menu, larger than the button.
    let early = at(&mut s, 5);
    let grown = matter_rects(&early)
        .into_iter()
        .find(|r| r.height() > picker.height() + 2.0 && r.height() < menu.height() - 2.0);
    assert!(grown.is_some(), "{:?}", matter_rects(&early));
    // Rested: the menu's surface is the menu.
    let mut list = at(&mut s, 6);
    for f in 7..80 {
        list = at(&mut s, f);
    }
    assert!(
        matter_rects(&list)
            .iter()
            .any(|r| (r.height() - menu.height()).abs() < 0.5),
        "{:?}",
        matter_rects(&list)
    );
    // The chosen line is under the arrows: a drop of matter inside the menu.
    assert!(
        matter_rects(&list).iter().any(|r| r.height() < 40.0
            && (r.x() - menu.x() - 4.0).abs() < 0.5
            && (r.width() - menu.width() + 8.0).abs() < 0.5),
        "{:?}",
        matter_rects(&list)
    );
    let Some(gpu) = gpu() else { return };
    let mut s2 = surface(ControlStyle::AbstractWaves, ColorScheme::Dark);
    let p2 = s2.rects_of("Picker")[1];
    at(&mut s2, 1);
    click_at(&mut s2, Point::new(p2.max_x() - 20.0, p2.center().y), 2);
    for f in 3..=6 {
        at(&mut s2, f);
    }
    render(&gpu, &mut s2, "morph-opening");
    for f in 7..60 {
        at(&mut s2, f);
    }
    render(&gpu, &mut s2, "menu-open");
    drop(list);
    // Chosen: the menu is gone at once, its matter shrinks back into the button.
    let items: Vec<_> = s
        .rects_of("MenuItem")
        .into_iter()
        .filter(|r| r.width() > 0.0)
        .collect();
    click_at(&mut s, items[1].center(), 81);
    assert_eq!(open_menu(&s).width(), 0.0);
    let closing = at(&mut s, 84);
    assert!(
        matter_rects(&closing)
            .iter()
            .any(|r| r.height() > picker.height() + 2.0),
        "the surface shrinks back: {:?}",
        matter_rects(&closing)
    );
    render(&gpu, &mut s, "morph-closing");
}

#[test]
fn the_classic_menu_opens_with_its_choice_over_its_button() {
    let mut s = surface(ControlStyle::Classic, ColorScheme::Light);
    let picker = s.rects_of("Picker")[1];
    click_at(&mut s, Point::new(picker.max_x() - 20.0, picker.center().y), 2);
    let line = chosen_line(&s);
    assert!(
        (line.center().y - picker.center().y).abs() < 0.5,
        "{line:?} {picker:?}"
    );
    assert!(matter_rects(s.draw_list()).is_empty());
}

#[test]
fn a_popover_grows_out_of_its_view() {
    let shown = std::rc::Rc::new(std::cell::Cell::new(None::<State<bool>>));
    let keep = shown.clone();
    let mut s = Surface::new(component(move || {
        let open = State::new(false);
        keep.set(Some(open));
        VStack![
            Button("Info", || {}).popover(open, Text("A popover of matter").padding(8)),
            Spacer(),
        ]
        .padding(40)
    }));
    s.set_system_appearance(ColorScheme::Dark, None);
    s.resize(Size::new(W as f32, H as f32), 1.0);
    at(&mut s, 1);
    let button = s.rects_of("Button")[0];
    shown.take().unwrap().set(true);
    at(&mut s, 2);
    let early = at(&mut s, 4);
    let layer = s.rects_of("Popover")[0];
    assert!(layer.width() > 0.0);
    let mid = matter_rects(&early)
        .into_iter()
        .find(|r| r.width() > button.width() + 2.0 && r.width() < layer.width() - 2.0);
    assert!(mid.is_some(), "{:?} {button:?} {layer:?}", matter_rects(&early));
    let mut list = early;
    for f in 5..80 {
        list = at(&mut s, f);
    }
    assert!(
        matter_rects(&list)
            .iter()
            .any(|r| (r.width() - (layer.width() - 24.0)).abs() < 1.0
                || (r.width() - layer.width()).abs() < 1.0),
        "{:?} {layer:?}",
        matter_rects(&list)
    );
}

#[test]
fn a_submenu_grows_out_of_its_line() {
    let mut s = Surface::new(component(|| {
        VStack![
            Menu(
                "Object",
                vec![
                    Menu("Color", vec![Button("Red", || {}), Button("Blue", || {})]),
                    Button("Duplicate", || {}),
                ],
            ),
            Spacer(),
        ]
        .padding(40)
    }));
    s.set_system_appearance(ColorScheme::Dark, None);
    s.resize(Size::new(W as f32, H as f32), 1.0);
    at(&mut s, 1);
    let menu_button = s.rects_of("Picker")[0];
    click_at(
        &mut s,
        Point::new(menu_button.max_x() - 20.0, menu_button.center().y),
        2,
    );
    for f in 3..60 {
        at(&mut s, f);
    }
    let row = s
        .rects_of("Submenu")
        .into_iter()
        .find(|r| r.width() > 0.0)
        .expect("the open menu's line");
    s.handle(InputEvent::PointerMoved {
        position: row.center(),
    });
    at(&mut s, 61);
    let early = at(&mut s, 63);
    let sub = s
        .rects_of("Menu")
        .into_iter()
        .rfind(|r| r.width() > 0.0 && r.x() >= row.max_x() - 1.0)
        .expect("the submenu, beside its line");
    let between = matter_rects(&early)
        .into_iter()
        .find(|r| r.x() < sub.x() - 1.0 && r.max_x() > row.max_x() - 1.0 && r.height() < sub.height() - 1.0);
    assert!(
        between.is_some(),
        "on its way out of the line: {:?} {row:?} {sub:?}",
        matter_rects(&early)
    );
    let mut list = early;
    for f in 64..120 {
        list = at(&mut s, f);
    }
    assert!(
        matter_rects(&list)
            .iter()
            .any(|r| (r.x() - sub.x()).abs() < 0.5 && (r.height() - sub.height()).abs() < 0.5),
        "rested: {:?} {sub:?}",
        matter_rects(&list)
    );
    if let Some(gpu) = gpu() {
        render(&gpu, &mut s, "submenu-open");
    }
}

#[test]
fn the_menu_button_is_the_surface_that_grows() {
    let mut s = surface(ControlStyle::AbstractWaves, ColorScheme::Dark);
    let picker = s.rects_of("Picker")[1];
    let button = Point::new(picker.max_x() - 20.0, picker.center().y);
    let before = matter_rects(&at(&mut s, 1));
    let in_picker = |r: &veka::foundation::Rect| {
        r.y() >= picker.y() - 0.5 && r.max_y() <= picker.max_y() + 0.5 && r.x() >= picker.x() - 0.5
    };
    let bar = *before.iter().find(|r| in_picker(r)).expect("the button at rest");
    click_at(&mut s, button, 2);
    let early = at(&mut s, 3);
    // One surface: the button's capsule is not drawn beside the one growing out of it.
    assert!(!matter_rects(&early).contains(&bar), "{:?}", matter_rects(&early));
    let Some(gpu) = gpu() else { return };
    for f in [3, 4, 5, 7] {
        at(&mut s, f);
        render(&gpu, &mut s, &format!("morph-frame-{f}"));
    }
}

/// A color picker's well: round in Abstract Waves (its corners are the background, not the color),
/// with a ring while the pointer is over it.
#[test]
fn the_color_well_is_round_and_answers_the_pointer() {
    let Some(gpu) = gpu() else { return };
    let mut s = Surface::new(component(|| {
        let color = State::new(Color::hex(0xff3276));
        ColorPicker("Fill", color)
            .into_element()
            .padding(20)
            .frame_width(220)
            .background(Color::Black)
            .preferred_color_scheme(Some(ColorScheme::Dark))
    }));
    s.resize(Size::new(W as f32, H as f32), 1.0);
    s.frame();
    let well = s.rects_of("ColorWell")[0];
    let frame = FrameInfo {
        width: W,
        height: H,
        scale: 1.0,
    };
    let pixel = |img: &[u8], x: f32, y: f32| {
        let i = ((y as u32 * W + x as u32) * 4) as usize;
        [img[i], img[i + 1], img[i + 2]]
    };
    let rest = render_to_rgba(&gpu, &s.frame().clone(), frame);
    let center = pixel(&rest, well.center().x, well.center().y);
    assert!(center[0] > 200 && center[1] < 120, "center {center:?}");
    let corner = pixel(&rest, well.x() + 1.0, well.y() + 1.0);
    assert!(corner.iter().all(|&c| c < 60), "corner {corner:?}");
    if let Ok(dir) = std::env::var("VEKA_DUMP_DIR") {
        std::fs::write(format!("{dir}/color-well.rgba"), &rest).unwrap();
    }

    // Over it: a ring around the well.
    let strokes = |l: &DrawList| {
        l.commands
            .iter()
            .filter(|c| matches!(c, DrawCommand::StrokeShape { .. }))
            .count()
    };
    let before = strokes(&s.frame().clone());
    s.handle(InputEvent::PointerMoved {
        position: well.center(),
    });
    let over = s.frame().clone();
    assert_eq!(strokes(&over), before + 1, "{over}");
    if let Ok(dir) = std::env::var("VEKA_DUMP_DIR") {
        std::fs::write(
            format!("{dir}/color-well-hover.rgba"),
            render_to_rgba(&gpu, &over, frame),
        )
        .unwrap();
    }
    // Pressed: dimmed.
    s.handle(InputEvent::PointerDown {
        position: well.center(),
        button: PointerButton::Primary,
    });
    let pressed = s.frame().clone();
    assert!(
        pressed
            .commands
            .iter()
            .any(|c| matches!(c, DrawCommand::PushLayer { opacity } if *opacity < 1.0)),
        "{pressed}"
    );
}

/// The very steep rim of a button's matter reads inside the button or right around it, not what is far
/// around: a line above, dark on light or light on dark, must not show as fragments along its bottom edge.
#[test]
fn the_rim_of_a_button_does_not_show_what_is_far_from_it() {
    let Some(gpu) = gpu() else { return };
    for (scheme, background, ink) in [
        (ColorScheme::Light, Color::White, Color::Black),
        (ColorScheme::Dark, Color::Black, Color::White),
    ] {
        let draw = |bar: Color| {
            let mut s = Surface::new(component(move || {
                ZStack![
                    Rectangle().fill(background),
                    VStack![spacing: 0;
                        Spacer().frame_height(20.0),
                        Rectangle().fill(bar).frame_height(50.0),
                        Spacer().frame_height(60.0),
                        HStack![spacing: 24;
                            Button("Update", || {}),
                            Button("Install", || {}).button_style(ButtonStyle::Prominent),
                        ],
                        Spacer(),
                    ],
                ]
            }));
            s.set_system_appearance(scheme, None);
            s.resize(Size::new(320.0, 240.0), 2.0);
            s.frame();
            let buttons = s.rects_of("Button");
            let list = s.frame().clone();
            let frame = FrameInfo {
                width: 640,
                height: 480,
                scale: 2.0,
            };
            (buttons, render_to_rgba(&gpu, &list, frame))
        };
        let (buttons, under_bar) = draw(ink);
        let (_, alone) = draw(background);
        assert_eq!(buttons.len(), 2);
        for r in buttons {
            // The bar is farther from the button than the button is tall.
            assert!(r.origin.y - 70.0 > r.height(), "{r:?}");
            let mut seen = 0;
            for y in (r.origin.y * 2.0) as u32..(r.max_y() * 2.0) as u32 + 4 {
                for x in (r.origin.x * 2.0) as u32 - 4..(r.max_x() * 2.0) as u32 + 4 {
                    let i = ((y * 640 + x) * 4) as usize;
                    if (0..3).any(|c| under_bar[i + c].abs_diff(alone[i + c]) > 40) {
                        seen += 1;
                    }
                }
            }
            assert_eq!(seen, 0, "{scheme:?}: pixels of the bar seen at the button {r:?}");
        }
    }
}

/// The chroma of each surface of matter, in drawing order.
fn chromas(list: &DrawList) -> Vec<f32> {
    list.commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Backdrop {
                effect: BackdropEffect::Material(m),
                ..
            } => match &m.kind {
                veka_graphics::MaterialKind::AbstractWaves(w) => Some(w.chroma),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

#[test]
fn a_control_is_neutral_at_rest_and_takes_color_when_touched() {
    let mut s = Surface::new(component(|| Button("Cancel", || {}).padding(40)));
    s.resize(Size::new(300.0, 160.0), 1.0);
    assert_eq!(chromas(&s.frame().clone()), [0.0]);
    let position = s.rects_of("Button")[0].center();
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerMoved { position });
    s.handle(InputEvent::PointerDown { position, button });
    for i in 1..40 {
        s.frame_at(veka_foundation::Instant::from_nanos(i * 16_666_667));
    }
    assert!(chromas(&s.frame().clone())[0] > 0.8);
}

#[test]
fn a_vivid_panel_is_colored_and_follows_the_tint() {
    let spectrum = |view: fn() -> Element| {
        let mut s = Surface::new(component(view));
        s.resize(Size::new(300.0, 160.0), 1.0);
        let list = s.frame().clone();
        let found = list.commands.iter().find_map(|c| match c {
            DrawCommand::Backdrop {
                effect: BackdropEffect::Material(m),
                ..
            } => match &m.kind {
                veka_graphics::MaterialKind::AbstractWaves(w) => Some((w.chroma, w.spectrum[1])),
                _ => None,
            },
            _ => None,
        });
        found.expect("matter")
    };
    let (chroma, veka) = spectrum(|| GroupBox(Text("Card")));
    assert_eq!(chroma, 0.0);
    let (chroma, tinted) = spectrum(|| {
        GroupBox(Text("Card"))
            .tint(Color::hex(0xffcc00))
            .vibrance(veka::ui::Vibrance::Vivid)
    });
    assert!(chroma > 0.0);
    assert_ne!(veka, tinted);
    assert!(tinted.r > tinted.b);
}

#[test]
fn a_light_tint_gets_a_dark_title() {
    let title = |tint: Option<u32>| {
        let mut s = Surface::new(component(move || {
            let b = Button("Save", || {}).button_style(ButtonStyle::Prominent);
            match tint {
                Some(c) => b.tint(Color::hex(c)),
                None => b,
            }
        }));
        s.resize(Size::new(300.0, 160.0), 1.0);
        let list = s.frame().clone();
        let color = list.commands.iter().find_map(|c| match c {
            DrawCommand::Glyphs(run) => Some(run.paint.average()),
            _ => None,
        });
        color.expect("a title").r
    };
    assert!(title(None) > 0.9);
    assert!(title(Some(0x007aff)) > 0.9);
    assert!(title(Some(0xffcc00)) < 0.1);
}
