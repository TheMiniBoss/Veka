//! The cost of events: pointer moves do not rebuild the tree, the frame does it once; a press still sees the
//! tree as the last events left it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(view: Element) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    s
}

fn down(s: &mut Surface, x: f32, y: f32) {
    s.handle(InputEvent::PointerDown {
        position: Point::new(x, y),
        button: PointerButton::Primary,
    });
}

fn moved(s: &mut Surface, x: f32, y: f32) {
    s.handle(InputEvent::PointerMoved {
        position: Point::new(x, y),
    });
}

fn up(s: &mut Surface, x: f32, y: f32) {
    s.handle(InputEvent::PointerUp {
        position: Point::new(x, y),
        button: PointerButton::Primary,
    });
}

#[test]
fn a_drag_that_writes_a_state_rebuilds_once_per_frame_not_per_move() {
    let builds = Rc::new(Cell::new(0));
    let seen = Rc::new(RefCell::new(Vec::new()));
    let (b, s2) = (builds.clone(), seen.clone());
    let mut s = surface(component(move || {
        b.set(b.get() + 1);
        let x = State::new(0.0f32);
        s2.borrow_mut().push(x.get());
        HStack![spacing: 0;
            VStack![spacing: 0;
                Rectangle()
                    .frame(100, 100)
                    .gesture(DragGesture::new().on_changed(move |v| x.set(v.translation.x))),
                Spacer()
            ],
            Spacer()
        ]
    }));
    let before = builds.get();
    down(&mut s, 20.0, 20.0);
    for i in 1..=50 {
        moved(&mut s, 20.0 + i as f32 * 2.0, 20.0);
    }
    assert_eq!(builds.get(), before, "no rebuild inside the moves");
    assert!(s.needs_frame());
    s.frame();
    assert_eq!(builds.get(), before + 1, "one rebuild for the frame");
    assert_eq!(seen.borrow().last().copied(), Some(100.0), "the last position");
    up(&mut s, 120.0, 20.0);
}

#[test]
fn hover_uses_the_geometry_of_the_last_frame_then_the_new_one() {
    let wide: Rc<Cell<Option<State<bool>>>> = Rc::new(Cell::new(None));
    let hovered = Rc::new(Cell::new(false));
    let (w, h) = (wide.clone(), hovered.clone());
    let mut s = surface(component(move || {
        let is_wide = State::new(false);
        w.set(Some(is_wide));
        let h = h.clone();
        HStack![spacing: 0;
            VStack![spacing: 0;
                Rectangle()
                    .frame(if is_wide.get() { 300.0 } else { 100.0 }, 100.0)
                    .on_hover(move |on| h.set(on)),
                Spacer()
            ],
            Spacer()
        ]
    }));
    moved(&mut s, 50.0, 50.0);
    assert!(hovered.get());
    wide.get().expect("the state").set(true);
    moved(&mut s, 200.0, 50.0);
    assert!(!hovered.get(), "the square shown is still 100 wide");
    s.frame();
    moved(&mut s, 201.0, 50.0);
    assert!(hovered.get(), "the frame showed the wide square");
}

#[test]
fn a_press_after_a_state_change_sees_the_new_tree() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let l = log.clone();
    let mut s = surface(component(move || {
        let second = State::new(false);
        let l = l.clone();
        let label = if second.get() { "second" } else { "first" };
        HStack![spacing: 0;
            VStack![spacing: 0;
                Button(label, move || {
                    l.borrow_mut().push(label.to_string());
                    second.set(true);
                })
                .frame(100, 100),
                Spacer()
            ],
            Spacer()
        ]
    }));
    down(&mut s, 50.0, 50.0);
    up(&mut s, 50.0, 50.0);
    // No frame between the two clicks: the second one goes to the rebuilt button.
    moved(&mut s, 51.0, 50.0);
    down(&mut s, 50.0, 50.0);
    up(&mut s, 50.0, 50.0);
    assert_eq!(*log.borrow(), ["first", "second"]);
}
