//! Menus and popovers that do not fit in their window: the surface gives them apart, for the host to show them out
//! of the window, and they work as in it.

use std::cell::Cell;
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

const WINDOW: Size = Size::new(400.0, 60.0);

/// A dock at the bottom of a 1440 × 900 screen whose last 48 points are taken.
fn dock(view: impl View) -> Surface {
    let mut s = Surface::new(view);
    s.resize(WINDOW, 1.0);
    s.set_overlay_area(Some(Rect::new(-500.0, -780.0, 1440.0, 852.0)));
    s.frame();
    s
}

fn down(s: &mut Surface, p: Point, button: PointerButton) {
    s.handle(InputEvent::PointerMoved { position: p });
    s.handle(InputEvent::PointerDown { position: p, button });
    s.handle(InputEvent::PointerUp { position: p, button });
    s.frame();
}

fn click(s: &mut Surface, p: Point) {
    down(s, p, PointerButton::Primary);
}

fn lines(n: usize, chosen: &Rc<Cell<usize>>) -> Vec<Element> {
    (0..n)
        .map(|i| {
            let chosen = chosen.clone();
            Button(format!("Line {i}"), move || chosen.set(i + 1))
        })
        .collect()
}

#[test]
fn a_menu_too_tall_for_its_window_opens_out_of_it() {
    let chosen = Rc::new(Cell::new(0));
    let mut s = dock(Menu("Open", lines(10, &chosen)));
    assert!(s.outside().is_empty());
    click(&mut s, Point::new(200.0, 30.0));
    let (frame, id) = (s.outside()[0].frame(), s.outside()[0].id());
    assert_eq!(s.outside().len(), 1);
    // Above its button, which would be hidden otherwise: under it, the screen ends.
    assert!(frame.height() > WINDOW.height && frame.y() < -100.0, "{frame:?}");
    let rows = s.rects_of("MenuItem");
    assert_eq!(rows.len(), 10);
    assert!(rows.iter().all(|r| frame.contains(r.center())));
    assert!(rows[9].max_y() <= 30.0, "{rows:?} {frame:?}");
    s.frame();
    assert_eq!(s.outside()[0].id(), id);
    // Nothing of it in the window.
    let own = s.draw_list().painted_bounds(64);
    assert!(own.iter().all(|r| r.max_y() > -1.0), "{own:?}");
    let list = s.outside()[0].draw_list();
    assert!(!list.glyphs.is_empty() && list.behind.is_some());

    click(&mut s, rows[3].center());
    assert_eq!(chosen.get(), 4);
    assert!(s.outside().is_empty());
}

#[test]
fn a_menu_that_fits_stays_in_its_window() {
    let chosen = Rc::new(Cell::new(0));
    let mut s = Surface::new(Menu("Open", lines(3, &chosen)));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.set_overlay_area(Some(Rect::new(-500.0, -300.0, 1440.0, 852.0)));
    s.frame();
    click(&mut s, Point::new(200.0, 150.0));
    assert!(s.rects_of("MenuItem")[0].width() > 0.0);
    assert!(s.outside().is_empty());
}

#[test]
fn without_a_host_for_it_nothing_leaves_the_window() {
    let chosen = Rc::new(Cell::new(0));
    let mut s = dock(Menu("Open", lines(10, &chosen)));
    s.set_overlay_area(None);
    s.frame();
    click(&mut s, Point::new(200.0, 30.0));
    assert!(s.outside().is_empty());
    let menu = s.rects_of("Menu").into_iter().find(|r| r.height() > 0.0);
    assert!(menu.is_some_and(|r| r.y() >= 0.0 && r.max_y() <= WINDOW.height));
}

#[test]
fn a_context_menu_opens_from_the_point_and_a_press_elsewhere_closes_it() {
    let chosen = Rc::new(Cell::new(0));
    let view = Rectangle().fill(Color::Black).context_menu(lines(8, &chosen));
    let mut s = dock(view);
    let at = Point::new(120.0, 40.0);
    down(&mut s, at, PointerButton::Secondary);
    let menu = s.rects_of("MenuItem");
    assert!(
        menu[0].x() >= at.x && menu[7].max_y() <= at.y,
        "{menu:?}: above the point"
    );
    // A click in another app, told by the host.
    s.dismiss_outside();
    s.frame();
    assert!(s.outside().is_empty());
    // A click in the window.
    down(&mut s, at, PointerButton::Secondary);
    assert_eq!(s.outside().len(), 1);
    click(&mut s, Point::new(10.0, 10.0));
    assert!(s.outside().is_empty());
}

#[test]
fn a_submenu_follows_its_menu_out_of_the_window() {
    let chosen = Rc::new(Cell::new(0));
    let mut items = lines(5, &chosen);
    items.push(Menu("More", lines(2, &chosen)));
    let mut s = dock(Menu("Open", items));
    click(&mut s, Point::new(200.0, 30.0));
    let line = s.rects_of("Submenu")[0];
    s.handle(InputEvent::PointerMoved {
        position: line.center(),
    });
    s.frame();
    assert_eq!(s.outside().len(), 2);
    assert_ne!(s.outside()[0].id(), s.outside()[1].id());
    let (menu, sub) = (s.outside()[0].frame(), s.outside()[1].frame());
    assert!(sub.x() > menu.x() && sub.contains(Point::new(line.max_x() + 20.0, line.center().y)));
}

#[test]
fn a_popover_leaves_a_small_window_and_keeps_its_view() {
    let mut s = dock(component(|| {
        let open = State::new(true);
        Text("Clock").popover(open, Rectangle().frame(300, 200))
    }));
    let out = &s.outside()[0];
    assert!(out.frame().height() >= 224.0);
    let (clock, panel) = (s.rects_of("Text")[0], s.rects_of("Popover")[0]);
    assert!(panel.max_y() <= clock.y(), "{panel:?} over {clock:?}");
    assert!(!s.draw_list().glyphs.is_empty(), "its view is still drawn");
    s.handle(InputEvent::Key {
        key: veka_foundation::Key::Escape,
        modifiers: veka_foundation::Modifiers::NONE,
        pressed: true,
        repeat: false,
    });
    s.frame();
    assert!(s.outside().is_empty());
}
