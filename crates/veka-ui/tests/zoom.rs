//! Panels that come out of the control that opens them and go back into it: `Transition::zoom`, and the menus,
//! popovers and sheets on their way back.

use veka_foundation::Instant;
use veka_graphics::{BackdropEffect, DrawCommand, DrawList};
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn at(s: &mut Surface, seconds: f64) {
    s.frame_at(Instant::from_nanos((seconds * 1e9) as u64));
}

/// Frames at 60 per second from `from` to `to` seconds.
fn run(s: &mut Surface, from: f64, to: f64) {
    let n = ((to - from) * 60.0).round() as usize;
    for i in 1..=n {
        at(s, from + i as f64 / 60.0);
    }
}

fn surface(view: Element) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(600.0, 400.0), 1.0);
    run(&mut s, 0.0, 1.0);
    s
}

fn click(s: &mut Surface, at: Point) {
    s.handle(InputEvent::PointerMoved { position: at });
    for down in [true, false] {
        let button = PointerButton::Primary;
        s.handle(if down {
            InputEvent::PointerDown { position: at, button }
        } else {
            InputEvent::PointerUp { position: at, button }
        });
    }
}

fn glyphs(l: &DrawList) -> usize {
    l.commands
        .iter()
        .filter(|c| matches!(c, DrawCommand::Glyphs(_)))
        .count()
}

/// The first shape of each drop drawn (a surface made of shapes that fuse), and how many shapes it has.
fn drops(l: &DrawList) -> Vec<(Rect, u8)> {
    l.commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Backdrop {
                effect: BackdropEffect::Material(m),
                ..
            } if m.count > 0 => Some((m.shapes[0].rect, m.count)),
            _ => None,
        })
        .collect()
}

/// A button in the corner, and a panel at the bottom that it opens.
fn panel_view(open: State<bool>) -> Element {
    let mut views = vec![
        Rectangle()
            .frame(30, 30)
            .matched_transition_source("panel")
            .padding(10.0),
        Spacer(),
    ];
    if open.get() {
        views.push(
            Text("Details")
                .frame(300, 200)
                .material(Material::panel())
                .transition(Transition::zoom("panel")),
        );
    }
    veka_ui::views::stack(veka_ui::Axis::Vertical, Some(0.0), views)
        .frame(600, 400)
        .animation(Animation::snappy(), open.get())
}

fn with_panel() -> (Surface, State<bool>) {
    let cell = std::rc::Rc::new(std::cell::Cell::new(None));
    let out = cell.clone();
    let s = surface(component(move || {
        let open = State::new(false);
        out.set(Some(open));
        panel_view(open)
    }));
    (s, cell.get().unwrap())
}

#[test]
fn a_panel_pours_out_of_its_button() {
    let (mut s, open) = with_panel();
    let button = s.rects_of("Rectangle")[0];
    open.set(true);
    run(&mut s, 1.0, 1.0 + 3.0 / 60.0);
    let (drop, shapes) = drops(s.draw_list())[0];
    // It still holds on to the button, fused with what stays of it there.
    assert_eq!(shapes, 2);
    assert!(drop.intersection(&button).is_some(), "{drop:?} {button:?}");
    assert!(drop.height() > button.height(), "{drop:?}");
    run(&mut s, 1.05, 3.0);
    assert!(drops(s.draw_list()).is_empty(), "at rest, the panel alone");
    assert_eq!(s.texts(), ["Details"]);
    assert!(!s.is_animating());
}

#[test]
fn a_panel_goes_back_into_its_button_and_can_be_called_again() {
    let (mut s, open) = with_panel();
    open.set(true);
    run(&mut s, 1.0, 3.0);
    let texts = glyphs(s.draw_list());
    open.set(false);
    run(&mut s, 3.0, 3.05);
    assert_eq!(glyphs(s.draw_list()), texts, "its content goes with it");
    run(&mut s, 3.05, 3.15);
    let small = drops(s.draw_list())[0].0;
    assert!(small.width() < 290.0, "{small:?}");
    // Called again on the way: it goes on from there, once.
    open.set(true);
    at(&mut s, 3.15 + 1.0 / 60.0);
    let again = drops(s.draw_list());
    assert_eq!(again.len(), 1);
    assert!(
        (again[0].0.width() - small.width()).abs() < 60.0,
        "{small:?} {again:?}"
    );
    open.set(false);
    run(&mut s, 3.2, 5.0);
    assert!(drops(s.draw_list()).is_empty());
    assert_eq!(glyphs(s.draw_list()), 0);
}

#[test]
fn with_reduced_motion_a_panel_only_fades() {
    let (mut s, open) = with_panel();
    s.set_reduce_motion(true);
    run(&mut s, 1.0, 1.1);
    open.set(true);
    run(&mut s, 1.1, 1.2);
    assert!(drops(s.draw_list()).is_empty());
    assert!(
        s.draw_list()
            .commands
            .iter()
            .any(|c| matches!(c, DrawCommand::PushLayer { opacity } if *opacity < 1.0))
    );
}

#[test]
fn a_menu_takes_its_lines_back_into_its_button() {
    let mut s = surface(Menu(
        "File",
        vec![
            Button("Open", || {}),
            Button("Close", || {}),
            Button("Print", || {}),
        ],
    ));
    let rest = glyphs(s.draw_list());
    click(&mut s, Point::new(300.0, 200.0));
    run(&mut s, 1.0, 3.0);
    let open = glyphs(s.draw_list());
    assert!(open >= 3);
    click(&mut s, Point::new(20.0, 20.0));
    at(&mut s, 3.0 + 1.0 / 60.0);
    assert!(glyphs(s.draw_list()) >= 3, "the lines fade as the menu shrinks");
    run(&mut s, 3.02, 5.0);
    assert_eq!(glyphs(s.draw_list()), rest);
}

#[test]
fn a_sheet_comes_out_of_the_button_that_opens_it() {
    // The sheet is put on the whole window, as apps do; the button is somewhere in it.
    let mut s = surface(component(|| {
        let shown = State::new(false);
        VStack![
            HStack![Button("New", move || shown.set(true)), Spacer()],
            Spacer(),
        ]
        .frame(600, 400)
        .sheet(shown, Text("Sheet").frame(300, 200))
    }));
    let button = s.rects_of("Button")[0];
    click(&mut s, button.center());
    run(&mut s, 1.0, 1.0 + 2.0 / 60.0);
    let near = s.draw_list().commands.iter().any(|c| match c {
        DrawCommand::Backdrop {
            rect,
            effect: BackdropEffect::Material(_),
            ..
        } => rect.width() < 200.0 && rect.x() < 100.0 && rect.y() < 80.0 && rect.width() > button.width(),
        _ => false,
    });
    assert!(near, "the sheet starts at the button");
}

#[test]
fn a_moving_picker_keeps_its_bar_and_its_choices_together() {
    let cell = std::rc::Rc::new(std::cell::Cell::new(None));
    let out = cell.clone();
    let mut s = surface(component(move || {
        let wide = State::new(false);
        out.set(Some(wide));
        let choice = State::new(0usize);
        HStack![
            Rectangle().frame(if wide.get() { 200.0 } else { 20.0 }, 20.0),
            Picker("", choice, vec![(0usize, "One"), (1, "Two")]).picker_style(PickerStyle::Menu),
        ]
        .animation(Animation::linear(1.0), wide.get())
    }));
    cell.get().unwrap().set(true);
    at(&mut s, 1.0);
    at(&mut s, 1.5);
    let moved = s
        .draw_list()
        .commands
        .iter()
        .any(|c| matches!(c, DrawCommand::PushTransform(t) if t.tx.abs() > 30.0));
    assert!(moved, "drawn at its place, in a translation");
}

#[test]
fn the_line_of_a_split_view_moves_with_its_panes() {
    let cell = std::rc::Rc::new(std::cell::Cell::new(None));
    let out = cell.clone();
    let mut s = surface(component(move || {
        let open = State::new(false);
        out.set(Some(open));
        let fill = || Flex::new().max(f32::INFINITY);
        let mut panes = vec![Rectangle().frame_flex(fill().min(100.0), fill())];
        if open.get() {
            panes.push(
                Text("Details")
                    .frame_flex(Flex::new().min(200.0).ideal(200.0).max(200.0), fill())
                    .transition(Transition::zoom("nowhere")),
            );
        }
        HSplitView(panes).animation(Animation::linear(1.0), open.get())
    }));
    cell.get().unwrap().set(true);
    at(&mut s, 1.0);
    at(&mut s, 1.5);
    let line = s.draw_list().commands.iter().find_map(|c| match c {
        DrawCommand::FillShape { rect, .. } if rect.width() == 1.0 => Some(rect.x()),
        _ => None,
    });
    // Halfway between the window's edge and its place, 200 points from it.
    let x = line.expect("the line");
    assert!((x - 500.0).abs() < 2.0, "{x}");
}

/// The surfaces of matter drawn, larger than `least` across.
fn matter(l: &DrawList, least: f32) -> Vec<Rect> {
    l.commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Backdrop {
                rect,
                effect: BackdropEffect::Material(_),
                ..
            } if rect.width() > least => Some(*rect),
            _ => None,
        })
        .collect()
}

#[test]
fn a_color_picker_opens_from_its_swatch() {
    for inline in [false, true] {
        let mut s = surface(component(move || {
            let color = State::new(Color::Red);
            VStack![
                ColorPicker("Background", color).inline_components(inline),
                Spacer()
            ]
            .padding(20)
            .frame(600, 400)
        }));
        let row = s.rects_of("Canvas").into_iter().find(|r| r.x() > 300.0).unwrap();
        let before = matter(s.draw_list(), 40.0).len();
        click(&mut s, row.center());
        run(&mut s, 1.0, 1.0 + 1.0 / 60.0);
        let first = matter(s.draw_list(), 0.0);
        assert!(first.iter().any(|r| r.contains(row.center())), "{first:?}");
        assert!(
            first.iter().all(|r| r.width() < 200.0),
            "not out of the whole row: {first:?}"
        );
        run(&mut s, 1.1, 2.5);
        let panels = matter(s.draw_list(), 220.0);
        assert_eq!(panels.len(), 1, "one panel, {before} surfaces before: {panels:?}");
    }
}

#[test]
fn the_button_of_a_sheet_stays_readable_over_it() {
    let mut s = surface(component(|| {
        let shown = State::new(false);
        VStack![
            HStack![Button("New", move || shown.set(true)), Spacer()],
            Spacer(),
        ]
        .frame(600, 400)
        .sheet(shown, Text("Sheet").frame(300, 200))
    }));
    let button = s.rects_of("Button")[0];
    click(&mut s, button.center());
    run(&mut s, 1.0, 1.0 + 2.0 / 60.0);
    let list = &s.draw_list().commands;
    let sheet = list.iter().rposition(|c| {
        matches!(c, DrawCommand::Backdrop { rect, effect: BackdropEffect::Material(_), .. }
            if rect.width() > button.width() + 2.0)
    });
    let text = list.iter().rposition(|c| matches!(c, DrawCommand::Glyphs(_)));
    assert!(text > sheet, "{text:?} {sheet:?}");
}

#[test]
fn a_sheet_far_from_its_button_only_fades() {
    let mut s = Surface::new(component(|| {
        let shown = State::new(false);
        VStack![
            HStack![Button("x", move || shown.set(!shown.get())), Spacer()],
            Spacer(),
        ]
        .frame(1400, 900)
        .sheet(shown, Button("Cancel", move || shown.set(false)).frame(300, 160))
    }));
    s.resize(Size::new(1400.0, 900.0), 1.0);
    run(&mut s, 0.0, 1.0);
    let button = s.rects_of("Button")[0];
    // The surfaces larger than a button, on every frame of the way: all of them in the sheet's place.
    let way = |s: &mut Surface, from: f64| {
        let mut seen = Vec::new();
        for i in 1..12 {
            at(s, from + i as f64 / 60.0);
            seen.extend(matter(s.draw_list(), 100.0));
        }
        run(s, from + 0.2, from + 1.5);
        assert!(!seen.is_empty(), "it fades, over several frames");
        assert!(seen.iter().all(|r| *r == seen[0]), "{seen:?}");
        assert!(seen[0].x() > 400.0, "{seen:?}");
    };
    click(&mut s, button.center());
    way(&mut s, 1.0);
    let cancel = s.rects_of("Button")[1];
    click(&mut s, cancel.center());
    way(&mut s, 3.0);
    assert!(matter(s.draw_list(), 100.0).is_empty());
}
