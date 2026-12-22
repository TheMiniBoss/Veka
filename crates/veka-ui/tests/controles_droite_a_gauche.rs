//! Right to left, the controls Veka draws fill from the right, and a horizontal scroll starts on the right.

use std::cell::Cell;
use std::rc::Rc;

use veka_graphics::DrawCommand;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(view: impl View + 'static) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    s
}

fn mirrors(s: &Surface) -> usize {
    s.draw_list()
        .commands
        .iter()
        .filter(|c| matches!(c, DrawCommand::PushTransform(t) if t.a == -1.0))
        .count()
}

/// A slider of 0 to 100 in `direction`, clicked near its left end: its value.
fn slider_clicked_on_the_left(direction: LayoutDirection) -> (f64, usize) {
    let cell: Rc<Cell<Option<State<f64>>>> = Rc::new(Cell::new(None));
    let c = cell.clone();
    let mut s = surface(component(move || {
        let v = State::new(50.0);
        c.set(Some(v));
        Slider(v, 0.0..=100.0)
            .frame_width(200)
            .layout_direction(direction)
    }));
    let mirrored = mirrors(&s);
    let r = s.rects_of("Slider")[0];
    let p = Point::new(r.x() + 12.0, r.center().y);
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerDown { position: p, button });
    s.handle(InputEvent::PointerUp { position: p, button });
    for _ in 0..40 {
        s.frame();
    }
    (cell.get().unwrap().get(), mirrored)
}

#[test]
fn a_slider_fills_from_the_right() {
    let (ltr, m0) = slider_clicked_on_the_left(LayoutDirection::LeftToRight);
    let (rtl, m1) = slider_clicked_on_the_left(LayoutDirection::RightToLeft);
    assert!(ltr < 10.0, "{ltr}");
    assert!(rtl > 90.0, "{rtl}");
    assert_eq!((m0, m1), (0, 1));
}

#[test]
fn toggles_progress_and_gauges_are_mirrored() {
    let s = surface(
        VStack![
            Toggle("Wi-Fi", Bind::new(|| true, |_| {})),
            ProgressViewValue(0.3, 1.0),
        ]
        .layout_direction(LayoutDirection::RightToLeft),
    );
    assert_eq!(mirrors(&s), 2);
}

#[test]
fn a_horizontal_scroll_starts_on_the_right() {
    let row = || HStack![spacing: 0; Rectangle().frame(300, 50), Rectangle().frame(300, 50), Rectangle().frame(300, 50)];
    let s = surface(
        ScrollView![.horizontal; row()]
            .frame(400, 60)
            .layout_direction(LayoutDirection::RightToLeft),
    );
    let view = s.rects_of("ScrollView")[0];
    // Its first view, on the right of the row, is visible at the right end of the scroll view.
    let first = s.rects_of("Rectangle")[0];
    assert_eq!(first.max_x(), view.max_x());
}

/// Seen on a real Mac: right to left, the texts of a segmented picker were on the left but its track and
/// its clicks stayed on the right.
#[test]
fn a_segmented_picker_takes_clicks_on_its_texts() {
    for style in [ControlStyle::AbstractWaves, ControlStyle::Classic] {
        let chosen: Rc<Cell<usize>> = Rc::new(Cell::new(0));
        let (get, set) = (chosen.clone(), chosen.clone());
        let bind = Bind::new(move || get.get(), move |v| set.set(v));
        let mut s = surface(component(move || {
            Picker("Shape", bind.clone(), [(0, "Circle"), (1, "Square"), (2, "Star")])
                .picker_style(PickerStyle::Segmented)
                .control_style(style)
                .frame_width(360)
                .layout_direction(LayoutDirection::RightToLeft)
        }));
        let i = s.texts().iter().position(|t| t == "Square").unwrap();
        let p = s.rects_of("Text")[i].center();
        assert!(p.x < 200.0, "mirrored: {p:?}");
        let button = PointerButton::Primary;
        s.handle(InputEvent::PointerDown { position: p, button });
        s.handle(InputEvent::PointerUp { position: p, button });
        s.frame();
        assert_eq!(chosen.get(), 1, "{style:?}");
    }
}

#[test]
fn a_date_reads_left_to_right() {
    let s = surface(
        DatePicker("Day", Bind::new(|| DateTime::default(), |_| {}))
            .into_element()
            .layout_direction(LayoutDirection::RightToLeft),
    );
    let texts = s.texts();
    let at = |t: &str| {
        let i = texts
            .iter()
            .position(|x| x == t)
            .unwrap_or_else(|| panic!("{t}: {texts:?}"));
        s.rects_of("Text")[i].x()
    };
    // The label is on the right of the field, and the field's year on its left.
    let dashes = texts.iter().position(|x| x == "-").unwrap();
    assert!(at("Day") > s.rects_of("Text")[dashes].x(), "{texts:?}");
    assert!(s.rects_of("Text")[dashes - 1].x() < s.rects_of("Text")[dashes].x());
}
