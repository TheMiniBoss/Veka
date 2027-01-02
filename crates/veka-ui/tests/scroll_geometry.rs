//! Step 14, PR 2: `.on_scroll_geometry_change` and `.default_scroll_anchor(UnitPoint::BOTTOM)`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use veka_foundation::Instant;
use veka_ui::prelude::*;
use veka_ui::views::{ScrollAxes, ScrollGeometry, scroll_view};

fn row_views(n: usize) -> Element {
    let rows = (0..n)
        .map(|i| Text(format!("Ligne {i}")).frame(280, 40).id(i as i64))
        .collect();
    veka_ui::views::stack(Axis::Vertical, Some(0.0), rows)
}

fn at(s: &mut Surface, t: f64) {
    s.frame_at(Instant::from_nanos((t * 1e9) as u64));
}

fn visible(s: &Surface, t: &str) -> bool {
    let texts = s.texts();
    let Some(i) = texts.iter().position(|x| x == t) else {
        return false;
    };
    let r = s.rects_of("Text")[i];
    r.y() >= -0.5 && r.max_y() <= 200.5
}

#[test]
fn the_geometry_of_a_scroll_view_is_read() {
    let seen: Rc<RefCell<Vec<ScrollGeometry>>> = Rc::default();
    let s2 = seen.clone();
    let mut s = Surface::new(
        scroll_view(ScrollAxes::VERTICAL, row_views(50))
            .on_scroll_geometry_change(move |g| s2.borrow_mut().push(g)),
    );
    s.resize(Size::new(300.0, 200.0), 1.0);
    at(&mut s, 1.0);
    let g = *seen.borrow().last().expect("reported after the first layout");
    assert_eq!(g.content_size.height, 2000.0);
    assert_eq!(g.container_size, Size::new(300.0, 200.0));
    assert_eq!(g.content_offset, Vector::new(0.0, 0.0));
    assert!(!g.is_at_bottom());
    assert_eq!(g.max_offset().y, 1800.0);
    let n = seen.borrow().len();
    at(&mut s, 1.1);
    assert_eq!(seen.borrow().len(), n, "nothing changed: nothing sent");

    // The wheel moves it: the new offset arrives.
    s.set_now(Instant::from_nanos(1_200_000_000));
    s.handle(veka_ui::InputEvent::Scroll {
        position: Point::new(150.0, 100.0),
        delta: Vector::new(0.0, 100.0),
        phase: ScrollPhase::Wheel,
    });
    let mut t = 1.2;
    while t < 2.5 {
        t += 1.0 / 60.0;
        at(&mut s, t);
    }
    let g = *seen.borrow().last().unwrap();
    assert!(g.content_offset.y > 50.0, "{g:?}");
    assert_eq!(g.visible_rect().y(), g.content_offset.y);
}

#[test]
fn a_list_anchored_at_the_bottom_stays_there_as_it_grows() {
    let count: Rc<Cell<Option<State<usize>>>> = Rc::default();
    let c = count.clone();
    let geometry: Rc<Cell<Option<ScrollGeometry>>> = Rc::default();
    let g2 = geometry.clone();
    let mut s = Surface::new(component(move || {
        let n = State::new(20usize);
        c.set(Some(n));
        let g3 = g2.clone();
        List![ForEach(0..n.get(), |&i| Text(format!("Ligne {i}")).id(i as i64))]
            .on_scroll_geometry_change(move |g| g3.set(Some(g)))
            .default_scroll_anchor(UnitPoint::BOTTOM)
    }));
    s.resize(Size::new(300.0, 200.0), 1.0);
    for i in 0..5 {
        at(&mut s, 1.0 + i as f64 * 0.02);
    }
    assert!(visible(&s, "Ligne 19"), "starts at the end: {:?}", s.texts());
    assert!(!visible(&s, "Ligne 0"));
    assert!(geometry.get().unwrap().is_at_bottom());

    // A line more: the list follows.
    let n = count.get().unwrap();
    n.set(21);
    for i in 0..5 {
        at(&mut s, 1.2 + i as f64 * 0.02);
    }
    assert!(visible(&s, "Ligne 20"), "{:?}", s.texts());
    assert!(geometry.get().unwrap().is_at_bottom());
}

#[test]
fn without_an_anchor_a_list_starts_at_the_top() {
    let mut s = Surface::new(component(|| {
        List![ForEach(0..20usize, |&i| Text(format!("Ligne {i}")).id(i as i64))]
    }));
    s.resize(Size::new(300.0, 200.0), 1.0);
    at(&mut s, 1.0);
    assert!(visible(&s, "Ligne 0"));
}
