//! `.cursor_at`: the cursor per part of a view (the handles of a gizmo in a canvas), even under a
//! gesture, and `.cursor` over a view that takes no pointer.

use veka_foundation::Cursor;
use veka_ui::InputEvent;
use veka_ui::prelude::*;

fn moved(s: &mut Surface, p: Point) -> Cursor {
    s.handle(InputEvent::PointerMoved { position: p });
    s.frame();
    s.cursor()
}

/// A "gizmo" of 200 × 100 at (20, 20): left half X arrows, top right corner four arrows, rest default.
fn gizmo() -> Element {
    Rectangle().fill(Color::Gray).frame(200, 100).cursor_at(|p| {
        if p.x < 100.0 {
            Some(Cursor::ResizeHorizontal)
        } else if p.y < 30.0 {
            Some(Cursor::ResizeAll)
        } else {
            None
        }
    })
}

#[test]
fn the_cursor_follows_the_area_even_under_a_gesture() {
    let mut s = Surface::new(VStack![gizmo().gesture(DragGesture::new()), Spacer()].padding(20));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    let r = s.rects_of("cursorAt")[0];
    assert_eq!(
        moved(&mut s, Point::new(r.x() + 10.0, r.y() + 50.0)),
        Cursor::ResizeHorizontal
    );
    assert_eq!(
        moved(&mut s, Point::new(r.x() + 150.0, r.y() + 10.0)),
        Cursor::ResizeAll
    );
    assert_eq!(
        moved(&mut s, Point::new(r.x() + 150.0, r.y() + 80.0)),
        Cursor::Arrow
    );
    assert_eq!(
        moved(&mut s, Point::new(r.max_x() + 30.0, r.y() + 10.0)),
        Cursor::Arrow
    );
}

#[test]
fn a_cursor_on_a_view_without_a_pointer() {
    let mut s =
        Surface::new(VStack![Rectangle().frame(100, 100).cursor(Cursor::Crosshair), Spacer()].padding(20));
    s.resize(Size::new(300.0, 300.0), 1.0);
    s.frame();
    let r = s.rects_of("cursorAt")[0];
    assert_eq!(moved(&mut s, r.center()), Cursor::Crosshair);
    assert_eq!(
        moved(&mut s, Point::new(r.max_x() + 50.0, r.center().y)),
        Cursor::Arrow
    );
}
