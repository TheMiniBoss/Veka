//! The third set of controls in Abstract Waves: text fields, a color picker, tabs, scroll bars and sheets.
//!
//! `VEKA_DUMP_DIR=dir` writes the pictures (`dir/*.rgba`, 760 × 420).
//!
//! Without a GPU (nor a software one such as lavapipe or WARP), the tests stop without failing.

use veka::prelude::*;
use veka::ui::{InputEvent, PointerButton};
use veka_graphics::{BackdropEffect, DrawCommand, DrawList, MaterialKind};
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

thread_local! {
    static SHEET: std::cell::Cell<Option<State<bool>>> = const { std::cell::Cell::new(None) };
    static TAB: std::cell::Cell<Option<State<i64>>> = const { std::cell::Cell::new(None) };
}

/// The fields, a color picker and tabs over a background with colors the matter can bend; a button
/// that presents a sheet.
fn gallery() -> impl View {
    let name = State::new(String::new());
    let secret = State::new("hunter2".to_string());
    let notes = State::new("Some notes\non two lines".to_string());
    let color = State::new(Color::hex(0x12b4ff));
    let tab = State::new(0i64);
    let sheet = State::new(false);
    SHEET.with(|s| s.set(Some(sheet)));
    TAB.with(|s| s.set(Some(tab)));
    ZStack![
        HStack![spacing: 0;
            Rectangle().fill(Color::hex(0xff3276)).frame_width(120),
            Rectangle().fill(Color::hex(0x12b4ff)).frame_width(120),
            Rectangle().fill(Color::hex(0x00f0d0)).frame_width(120),
            Spacer(),
        ],
        HStack![spacing: 24;
            VStack![spacing: 12;
                TextField("Name", name).frame_width(220),
                SecureField("Password", secret).frame_width(220),
                TextEditor(notes).frame(220, 70),
                ColorPicker("Color", color).into_element().frame_width(220),
                Button("Settings…", || {})
                    .sheet(sheet, Text("A sheet of matter").padding(40)),
            ],
            TabView(tab, [
                (0i64, "General", Text("General settings").padding(20)),
                (1, "Look", Text("Look settings").padding(20)),
                (2, "Keys", Text("Key settings").padding(20)),
            ])
            .frame(300, 200),
        ]
        .padding(24),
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

/// The surfaces with waves. A field at rest has none: only a flat limit that keeps its text readable.
fn matter_rects(list: &DrawList) -> Vec<veka::foundation::Rect> {
    list.commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Backdrop {
                effect: BackdropEffect::Material(m),
                rect,
                ..
            } if !matches!(&m.kind, MaterialKind::AbstractWaves(w) if w.intensity == 0.0) => Some(*rect),
            _ => None,
        })
        .collect()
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

fn render(gpu: &Gpu, s: &mut Surface, name: &str, frame: u64) {
    let list = at(s, frame);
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
    assert!(img.chunks(4).any(|p| p[0] != img[0]), "not a blank picture");
}

#[test]
fn at_rest_only_the_button_and_the_tabs_are_matter() {
    let mut s = surface(ControlStyle::AbstractWaves, ColorScheme::Dark);
    let list = at(&mut s, 1);
    // The sheet's button, the bar of the tabs and the chosen one; nothing else at rest (the fields are flat
    // wells).
    let button = s.rects_of("Button")[0];
    let matter = matter_rects(&list);
    assert_eq!(matter.len(), 3, "{matter:?}");
    assert_eq!(matter[0], button, "{matter:?}");
    // The tabs are a segmented picker, centered over the content.
    let tabs: Vec<_> = s
        .rects_of("Picker")
        .into_iter()
        .filter(|r| r.x() > 340.0 && r.width() > 0.0)
        .collect();
    assert_eq!(tabs.len(), 1, "the tabs: {tabs:?}");
    let classic = surface(ControlStyle::Classic, ColorScheme::Dark);
    assert!(
        classic
            .rects_of("Picker")
            .iter()
            .all(|r| r.width() == 0.0 || r.max_x() < 0.0 || r.x() < 340.0),
        "no visible picker in the classic tabs"
    );
}

#[test]
fn a_tab_is_chosen_from_the_capsule() {
    let mut s = surface(ControlStyle::AbstractWaves, ColorScheme::Light);
    let bar = s
        .rects_of("Picker")
        .into_iter()
        .find(|r| r.width() > 0.0 && r.x() > 340.0)
        .expect("the tabs (right of the fields)");
    // Three segments: the last one.
    click_at(
        &mut s,
        Point::new(bar.max_x() - bar.width() / 6.0, bar.center().y),
        2,
    );
    at(&mut s, 3);
    let tab = TAB.with(|t| t.get()).unwrap();
    assert_eq!(tab.get(), 2, "{bar:?}");
}

#[test]
fn a_focused_field_turns_into_neutral_matter_with_a_ring() {
    let mut s = surface(ControlStyle::AbstractWaves, ColorScheme::Dark);
    let field = s.rects_of("TextField")[0];
    let before = matter_rects(&at(&mut s, 1)).len();
    click_at(&mut s, field.center(), 2);
    let list = at(&mut s, 3);
    let m = matter_rects(&list);
    assert_eq!(m.len(), before + 1, "{m:?}");
    assert!(m.contains(&field), "{m:?} {field:?}");
    // Its waves only bend what is behind: no color and no light of their own under what is typed.
    for c in &list.commands {
        if let DrawCommand::Backdrop {
            effect: BackdropEffect::Material(m),
            rect,
            ..
        } = c
            && *rect == field
            && let MaterialKind::AbstractWaves(w) = &m.kind
        {
            assert_eq!((w.chroma, w.tuning.fold_light), (0.0, 0.0), "{w:?}");
        }
    }
    // The ring of the spectrum, a gradient, around the field.
    assert!(
        list.to_string()
            .lines()
            .any(|l| l.starts_with("stroke RoundedRectangle") && l.contains("linear(")),
        "{list}"
    );
    let Some(gpu) = gpu() else { return };
    render(&gpu, &mut s, "set3-field-focused", 4);
}

#[test]
fn a_sheet_grows_out_of_its_button_and_back() {
    let mut s = surface(ControlStyle::AbstractWaves, ColorScheme::Dark);
    let button = s.rects_of("Button")[0];
    let rest = matter_rects(&at(&mut s, 1));
    SHEET.with(|c| c.take()).unwrap().set(true);
    at(&mut s, 2);
    let early = at(&mut s, 5);
    let sheet = s
        .rects_of("Text")
        .into_iter()
        .find(|r| r.width() > 0.0 && r.x() > 200.0 && r.y() > 150.0);
    assert!(sheet.is_some());
    let grown = matter_rects(&early)
        .into_iter()
        .find(|r| r.width() > button.width() + 2.0 && r.height() > button.height() + 2.0);
    assert!(
        grown.is_some(),
        "on its way: {:?} {button:?}",
        matter_rects(&early)
    );
    // The window dims.
    assert!(early.to_string().contains("fill Rectangle"));
    let gpu = gpu();
    if let Some(gpu) = &gpu {
        render(gpu, &mut s, "set3-sheet-morph", 6);
    }
    for f in 7..80 {
        at(&mut s, f);
    }
    if let Some(gpu) = &gpu {
        render(gpu, &mut s, "set3-sheet-open", 80);
    }
    // Closed (Escape): the sheet shrinks back into its button.
    s.handle(InputEvent::Key {
        key: KeyEquivalent::Escape,
        modifiers: Modifiers::default(),
        pressed: true,
        repeat: false,
    });
    at(&mut s, 81);
    let closing = at(&mut s, 83);
    assert!(
        matter_rects(&closing)
            .iter()
            .any(|r| r.width() > button.width() + 2.0 && r.height() > button.height() + 2.0),
        "the surface shrinks back: {:?}",
        matter_rects(&closing)
    );
    for f in 84..160 {
        at(&mut s, f);
    }
    // The button and the tabs, as before.
    assert_eq!(matter_rects(&at(&mut s, 160)), rest);
}

#[test]
fn set3_renders_in_both_looks() {
    let Some(gpu) = gpu() else { return };
    for (style, scheme, name) in [
        (ControlStyle::AbstractWaves, ColorScheme::Dark, "set3-waves-dark"),
        (
            ControlStyle::AbstractWaves,
            ColorScheme::Light,
            "set3-waves-light",
        ),
        (ControlStyle::Classic, ColorScheme::Light, "set3-classic-light"),
    ] {
        let mut s = surface(style, scheme);
        render(&gpu, &mut s, name, 1);
    }
}

#[test]
fn a_dragged_scroll_thumb_turns_into_matter() {
    let mut s = Surface::new(component(|| {
        let rows = (0..60).map(|i| Text(format!("Row {i}")).frame(280, 40)).collect();
        ScrollView![veka::ui::views::stack(veka::ui::Axis::Vertical, Some(0.0), rows)]
    }));
    s.resize(Size::new(300.0, 200.0), 1.0);
    at(&mut s, 1);
    let x = 300.0 - 4.0;
    let p = Point::new(x, 10.0);
    s.handle(InputEvent::PointerMoved { position: p });
    s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerMoved {
        position: Point::new(x, 60.0),
    });
    let held = at(&mut s, 2);
    assert_eq!(matter_rects(&held).len(), 1, "{held}");
    s.handle(InputEvent::PointerUp {
        position: Point::new(x, 60.0),
        button: PointerButton::Primary,
    });
    let after = at(&mut s, 3);
    assert!(matter_rects(&after).is_empty());
}
