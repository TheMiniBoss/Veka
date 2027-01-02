//! Step 14, PR 4: a number field dragged sideways changes its value; a click types in it.

use std::cell::Cell;
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(cell: Rc<Cell<Option<State<f64>>>>) -> Surface {
    let mut s = Surface::new(component(move || {
        let v = State::new(10.0f64);
        cell.set(Some(v));
        VStack![
            TextFieldValue(
                "X",
                v,
                NumberFormat::number()
                    .precision(1)
                    .range(0.0..=50.0)
                    .draggable(0.5),
            )
            .frame_width(100),
            Text(format!("v {}", v.get())),
        ]
        .padding(20)
    }));
    s.resize(Size::new(300.0, 200.0), 1.0);
    s.frame();
    s
}

fn ev(s: &mut Surface, e: InputEvent) {
    s.handle(e);
    s.frame();
}

#[test]
fn dragging_changes_the_value_clicking_lets_you_type() {
    let cell = Rc::new(Cell::new(None));
    let mut s = surface(cell.clone());
    let v = cell.get().unwrap();
    let f = s.rects_of("TextField")[0].center();
    let b = PointerButton::Primary;
    ev(&mut s, InputEvent::PointerMoved { position: f });
    assert_eq!(s.cursor(), veka_foundation::Cursor::ResizeHorizontal);
    ev(
        &mut s,
        InputEvent::PointerDown {
            position: f,
            button: b,
        },
    );
    // Not focused by the press.
    ev(&mut s, InputEvent::Char('9'));
    ev(
        &mut s,
        InputEvent::PointerMoved {
            position: Point::new(f.x + 20.0, f.y),
        },
    );
    assert_eq!(v.get(), 20.0);
    // Clamped to the range.
    ev(
        &mut s,
        InputEvent::PointerMoved {
            position: Point::new(f.x + 200.0, f.y),
        },
    );
    assert_eq!(v.get(), 50.0);
    ev(
        &mut s,
        InputEvent::PointerMoved {
            position: Point::new(f.x - 10.0, f.y),
        },
    );
    assert_eq!(v.get(), 5.0);
    ev(
        &mut s,
        InputEvent::PointerUp {
            position: Point::new(f.x - 10.0, f.y),
            button: b,
        },
    );

    // A click without moving: the field takes the focus and one types.
    ev(
        &mut s,
        InputEvent::PointerDown {
            position: f,
            button: b,
        },
    );
    ev(
        &mut s,
        InputEvent::PointerUp {
            position: f,
            button: b,
        },
    );
    ev(
        &mut s,
        InputEvent::Key {
            key: KeyEquivalent::Character('a'),
            modifiers: Modifiers::COMMAND,
            pressed: true,
            repeat: false,
        },
    );
    for c in "12".chars() {
        ev(&mut s, InputEvent::Char(c));
    }
    ev(
        &mut s,
        InputEvent::Key {
            key: KeyEquivalent::Enter,
            modifiers: Modifiers::NONE,
            pressed: true,
            repeat: false,
        },
    );
    assert_eq!(v.get(), 12.0);
    // Focused, a drag selects text instead of changing the value.
    ev(
        &mut s,
        InputEvent::PointerDown {
            position: f,
            button: b,
        },
    );
    ev(
        &mut s,
        InputEvent::PointerMoved {
            position: Point::new(f.x + 30.0, f.y),
        },
    );
    ev(
        &mut s,
        InputEvent::PointerUp {
            position: Point::new(f.x + 30.0, f.y),
            button: b,
        },
    );
    assert_eq!(v.get(), 12.0);
}
