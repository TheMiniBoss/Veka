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
