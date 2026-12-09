//! Host mode without a window: what Veka takes of the host's events, the zones of the host, the rest
//! at idle, the host's clock, and the synchronous shutdown.
//!
//! Without a GPU (not even a software one) the tests stop without failing.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use veka_app::host::{Host, Taken};
use veka_ui::prelude::*;
use veka_ui::{InputEvent, Point, PointerButton, Rect, Size};

/// A panel on the left (a button, a text field), a zone of the host in the middle, and the void.
fn scene(clicks: Rc<Cell<u32>>, zone: Rc<RefCell<Vec<Rect>>>) -> impl View {
    let name = State::new(String::new());
    let zone = zone.clone();
    HStack![spacing: 0;
        VStack![spacing: 8;
            Button("Click", move || clicks.set(clicks.get() + 1)),
            TextField("Name", name),
        ]
        .padding(8)
        .frame(200, 300)
        .background(Color::rgb(0.2, 0.2, 0.2)),
        Rectangle()
            .fill(Color::rgba(0.0, 0.0, 0.0, 0.0))
            .frame(300, 300)
            .host_passthrough(move |r| zone.borrow_mut().push(r)),
    ]
    .frame(500, 300)
}

fn host(clicks: &Rc<Cell<u32>>, zone: &Rc<RefCell<Vec<Rect>>>) -> Option<Host> {
    let mut h = match Host::headless(component({
        let (c, z) = (clicks.clone(), zone.clone());
        move || scene(c.clone(), z.clone())
    })) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("no GPU, test skipped: {e}");
            return None;
        }
    };
    h.resize(Size::new(800.0, 600.0), 1.0);
    h.render_rgba(0.0).expect("first picture");
    Some(h)
}

fn down(p: Point) -> InputEvent {
    InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    }
}

fn up(p: Point) -> InputEvent {
    InputEvent::PointerUp {
        position: p,
        button: PointerButton::Primary,
    }
}

fn mv(p: Point) -> InputEvent {
    InputEvent::PointerMoved { position: p }
}

fn center(h: &mut Host, name: &str, i: usize) -> Point {
    h.surface().rects_of(name)[i].center()
}

#[test]
fn pointer_taken_on_a_button_and_a_background_not_in_the_void_or_a_zone() {
    let (clicks, zone) = (Rc::new(Cell::new(0)), Rc::new(RefCell::new(Vec::new())));
    let Some(mut h) = host(&clicks, &zone) else { return };
    let button = center(&mut h, "Button", 0);
    assert_eq!(h.event(mv(button)), Taken::POINTER);
    // The background of the panel, away from any control.
    let panel = h.surface().rects_of("background")[0];
    assert_eq!(
        h.event(mv(Point::new(panel.x() + 3.0, panel.y() + panel.height() - 3.0))),
        Taken::POINTER
    );
    // The zone of the host: not taken, and the callback knew its rectangle.
    let zone_rect = *zone.borrow().last().expect("the zone was told its rectangle");
    assert_eq!(h.event(mv(zone_rect.center())), Taken::NONE);
    // The void, far from everything.
    assert_eq!(h.event(mv(Point::new(790.0, 590.0))), Taken::NONE);
    // A click on the button takes it and runs it.
    assert_eq!(h.event(down(button)), Taken::POINTER);
    assert_eq!(h.event(up(button)), Taken::POINTER);
    assert_eq!(clicks.get(), 1);
}

#[test]
fn a_drag_stays_with_the_view_that_took_it() {
    let (clicks, zone) = (Rc::new(Cell::new(0)), Rc::new(RefCell::new(Vec::new())));
    let Some(mut h) = host(&clicks, &zone) else { return };
    let button = center(&mut h, "Button", 0);
    let void = Point::new(790.0, 590.0);
    // Pressed on the button, moved out and released in the void: still Veka's, and no click.
    assert_eq!(h.event(down(button)), Taken::POINTER);
    assert_eq!(h.event(mv(void)), Taken::POINTER);
    assert_eq!(h.event(up(void)), Taken::POINTER);
    assert_eq!(clicks.get(), 0);
    // Pressed in the zone of the host, moved over the button, released there: the host's.
    let z = zone.borrow().last().copied().unwrap();
    assert_eq!(h.event(down(z.center())), Taken::NONE);
    assert_eq!(h.event(mv(button)), Taken::NONE);
    assert_eq!(h.event(up(button)), Taken::NONE);
    assert_eq!(clicks.get(), 0);
    // After the release, the pointer over the button is Veka's again.
    assert_eq!(h.event(mv(button)), Taken::POINTER);
}

#[test]
fn keyboard_and_text_follow_the_focus() {
    let (clicks, zone) = (Rc::new(Cell::new(0)), Rc::new(RefCell::new(Vec::new())));
    let Some(mut h) = host(&clicks, &zone) else { return };
    let key = |pressed| InputEvent::Key {
        key: KeyEquivalent::Character('a'),
        modifiers: Modifiers::NONE,
        pressed,
        repeat: false,
    };
    // Nothing has the focus: the host keeps the keyboard and the text.
    assert_eq!(h.wants(), Taken::NONE);
    assert_eq!(h.event(key(true)), Taken::NONE);
    assert_eq!(h.event(key(false)), Taken::NONE);
    assert_eq!(h.event(InputEvent::Char('a')), Taken::NONE);
    // A click in the text field gives it the focus.
    let field = center(&mut h, "TextField", 0);
    h.event(down(field));
    h.event(up(field));
    assert!(h.wants().keyboard() && h.wants().text(), "{:?}", h.wants());
    assert_eq!(h.event(key(true)), Taken::KEYBOARD);
    assert_eq!(h.event(InputEvent::Char('a')), Taken::TEXT);
    assert_eq!(h.event(key(false)), Taken::KEYBOARD);
    // A click in the game's zone takes the focus away: the host gets the keys again.
    let z = zone.borrow().last().copied().unwrap();
    h.event(down(z.center()));
    h.event(up(z.center()));
    assert!(!h.wants().keyboard());
    assert_eq!(h.event(key(true)), Taken::NONE);
}

#[test]
fn no_work_at_rest() {
    let (clicks, zone) = (Rc::new(Cell::new(0)), Rc::new(RefCell::new(Vec::new())));
    let Some(mut h) = host(&clicks, &zone) else { return };
    assert!(!h.needs_frame());
    assert!(h.render_rgba(1.0).is_none());
    // A change gives one picture, then rest again.
    let button = center(&mut h, "Button", 0);
    h.event(mv(button));
    h.event(down(button));
    assert!(h.needs_frame());
    let frame = h.render_rgba(2.0).expect("a picture");
    assert_eq!((frame.width, frame.height), (800, 600));
    assert_eq!(frame.pixels.len(), 800 * 600 * 4);
    // The button is made of Abstract Waves matter: its press swells it and sends a pulse through the
    // field, a few seconds of frames at most, then rest.
    if h.needs_frame() {
        h.event(up(button));
        // Frames as a host draws them, 60 per second, until the field rests.
        for i in 0..400 {
            h.render_rgba(3.0 + i as f64 / 60.0);
        }
    }
    assert!(!h.needs_frame());
    // The picture is not empty: the panel's background is drawn.
    let panel = h.surface().rects_of("background")[0];
    let i = (((panel.y() + 4.0) as usize * 800) + (panel.x() + 4.0) as usize) * 4;
    assert!(frame.pixels[i + 3] > 0, "{:?}", &frame.pixels[i..i + 4]);
    // Where nothing is drawn (the zone of the host), the picture is transparent: the host's scene shows.
    let z = zone.borrow().last().copied().unwrap().center();
    let j = ((z.y as usize * 800) + z.x as usize) * 4;
    assert_eq!(frame.pixels[j + 3], 0, "{:?}", &frame.pixels[j..j + 4]);
}

#[test]
fn the_host_gives_the_time() {
    // An animation advances with the time the host passes, not with a clock of Veka.
    let on = Rc::new(Cell::new(false));
    let Ok(mut h) = Host::headless(component({
        let on = on.clone();
        move || {
            let open = State::new(false);
            on.set(true);
            Rectangle()
                .fill(Color::rgb(1.0, 0.0, 0.0))
                .frame(100, 100)
                .opacity(if open.get() { 1.0 } else { 0.0 })
                .animation(Animation::linear(1.0), open.get())
                .on_appear(move || open.set(true))
        }
    })) else {
        return;
    };
    h.resize(Size::new(200.0, 200.0), 1.0);
    h.render_rgba(10.0).expect("first picture");
    // Half-way through the animation, a new picture is needed; once it is over, rest.
    assert!(h.needs_frame());
    h.render_rgba(10.5);
    assert!(h.needs_frame());
    h.render_rgba(12.0);
    h.render_rgba(12.1);
    assert!(!h.needs_frame());
}

#[test]
fn dropping_a_host_stops_everything_and_a_new_one_can_start() {
    let calls = Rc::new(Cell::new(0));
    let make = |calls: Rc<Cell<u32>>| {
        Host::headless(component(move || {
            let calls = calls.clone();
            Rectangle()
                .frame(50, 50)
                .host_passthrough(move |_| calls.set(calls.get() + 1))
        }))
    };
    let Ok(mut first) = make(calls.clone()) else {
        return;
    };
    first.resize(Size::new(100.0, 100.0), 1.0);
    first.render_rgba(0.0);
    assert_eq!(calls.get(), 1);
    drop(first);
    // Right away, on the same "window": a new host; the old callback never runs again.
    let mut second = make(calls.clone()).expect("a new host");
    second.resize(Size::new(100.0, 100.0), 1.0);
    second.render_rgba(0.0);
    assert_eq!(calls.get(), 2);
}

/// Data of the host read outside any `State` (here a label): `refresh` builds the view again.
#[test]
fn refresh_builds_the_view_again_with_the_host_data() {
    let label = Rc::new(RefCell::new(String::from("before")));
    let mut h = match Host::headless(component({
        let label = label.clone();
        move || Text(label.borrow().clone())
    })) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("no GPU, test skipped: {e}");
            return;
        }
    };
    h.resize(Size::new(200.0, 100.0), 1.0);
    h.render_rgba(0.0).expect("first picture");
    assert_eq!(h.surface().texts(), ["before"]);
    *label.borrow_mut() = "after".into();
    assert!(!h.needs_frame());
    h.refresh();
    assert!(h.needs_frame());
    assert!(h.render_rgba(1.0).is_some());
    assert_eq!(h.surface().texts(), ["after"]);
}
