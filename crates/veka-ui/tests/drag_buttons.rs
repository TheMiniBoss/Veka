//! A drag with the right or the middle button (a camera panned in a viewport), along the context menu that
//! opens on a right click that does not move.

use std::cell::RefCell;
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::views::DragValue;
use veka_ui::{InputEvent, PointerButton};

fn ev(s: &mut Surface, e: InputEvent) {
    s.handle(e);
    s.frame();
}

fn button(s: &mut Surface, down: bool, button: PointerButton, p: Point) {
    ev(
        s,
        if down {
            InputEvent::PointerDown { position: p, button }
        } else {
            InputEvent::PointerUp { position: p, button }
        },
    );
}

fn moved(s: &mut Surface, p: Point) {
    ev(s, InputEvent::PointerMoved { position: p });
}

/// Drags with `b` from `from` by `dx` in steps.
fn drag(s: &mut Surface, b: PointerButton, from: Point, dx: f32) {
    moved(s, from);
    button(s, true, b, from);
    for k in 1..=4 {
        moved(s, Point::new(from.x + dx * k as f32 / 4.0, from.y));
    }
    button(s, false, b, Point::new(from.x + dx, from.y));
}

#[test]
fn un_glisser_au_bouton_droit_ou_du_milieu() {
    let changed: Rc<RefCell<Vec<DragValue>>> = Rc::default();
    let ended: Rc<RefCell<Vec<DragValue>>> = Rc::default();
    let (c, e) = (changed.clone(), ended.clone());
    let mut s = Surface::new(
        Rectangle()
            .frame(300, 200)
            .gesture(
                DragGesture::new()
                    .buttons([PointerButton::Secondary, PointerButton::Middle])
                    .on_changed(move |v| c.borrow_mut().push(v))
                    .on_ended(move |v| e.borrow_mut().push(v)),
            )
            .context_menu(vec![Button("Supprimer", || {})])
            .context_menu_on_release(true),
    );
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    let ouvert = |s: &Surface| {
        s.rects_of("Text")
            .into_iter()
            .zip(s.texts())
            .any(|(r, t)| t == "Supprimer" && r.width() > 0.0)
    };
    let r = s.rects_of("gesture")[0];
    let p = Point::new(r.x() + 50.0, r.y() + 50.0);

    // The left button does not drag it.
    drag(&mut s, PointerButton::Primary, p, 80.0);
    assert!(changed.borrow().is_empty() && ended.borrow().is_empty());

    // The right one does: moves, a release with the button, no menu.
    drag(&mut s, PointerButton::Secondary, p, 80.0);
    assert!(changed.borrow().len() >= 3, "{}", changed.borrow().len());
    let end = ended.borrow()[0];
    assert_eq!(end.button, PointerButton::Secondary);
    assert!((end.translation.x - 80.0).abs() < 0.5, "{end:?}");
    assert!(!ouvert(&s));

    // The middle one too.
    drag(&mut s, PointerButton::Middle, p, -40.0);
    assert_eq!(ended.borrow().len(), 2);
    assert_eq!(ended.borrow()[1].button, PointerButton::Middle);
    assert!((ended.borrow()[1].translation.x + 40.0).abs() < 0.5);

    // A right click that does not move: the menu, no drag.
    button(&mut s, true, PointerButton::Secondary, p);
    button(&mut s, false, PointerButton::Secondary, p);
    assert!(ouvert(&s));
    assert_eq!(ended.borrow().len(), 2);
}
