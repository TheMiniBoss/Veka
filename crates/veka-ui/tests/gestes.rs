//! Gestures: drag, taps, hover, wheel, pinch, geometry, hit area.

use std::cell::RefCell;
use std::rc::Rc;

use veka_foundation::{Instant, ScrollPhase};
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

type Log = Rc<RefCell<Vec<String>>>;

fn log() -> Log {
    Rc::new(RefCell::new(Vec::new()))
}

fn surface(view: Element) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    s
}

fn at(s: &mut Surface, t: f64) {
    s.set_now(Instant::from_nanos((t * 1e9) as u64));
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

/// A 100 × 100 square at the top left corner of the window.
fn square(content: Element) -> Element {
    HStack![spacing: 0; VStack![spacing: 0; content.frame(100, 100), Spacer()], Spacer()]
}

#[test]
fn un_glisser_suit_le_pointeur_jusqu_au_relachement() {
    let l = log();
    let (a, b) = (l.clone(), l.clone());
    let mut s = surface(square(
        Rectangle().gesture(
            DragGesture::new()
                .on_changed(move |v| {
                    a.borrow_mut()
                        .push(format!("changed {} {}", v.translation.x, v.translation.y))
                })
                .on_ended(move |v| {
                    b.borrow_mut()
                        .push(format!("ended {} {}", v.location.x, v.location.y))
                }),
        ),
    ));
    at(&mut s, 1.0);
    down(&mut s, 20.0, 20.0);
    moved(&mut s, 25.0, 20.0);
    assert!(l.borrow().is_empty(), "under the minimum distance");
    at(&mut s, 1.05);
    moved(&mut s, 40.0, 20.0);
    // Outside the view, and outside the window: still followed.
    moved(&mut s, 500.0, 60.0);
    up(&mut s, 500.0, 60.0);
    assert_eq!(
        *l.borrow(),
        ["changed 20 0", "changed 480 40", "changed 480 40", "ended 500 60"]
    );
}

#[test]
fn la_vitesse_et_la_fin_prevue() {
    let v = Rc::new(RefCell::new(None));
    let w = v.clone();
    let mut s = surface(square(
        Rectangle().gesture(
            DragGesture::new()
                .minimum_distance(0.0)
                .on_ended(move |d| *w.borrow_mut() = Some(d)),
        ),
    ));
    at(&mut s, 1.0);
    down(&mut s, 10.0, 10.0);
    at(&mut s, 1.05);
    moved(&mut s, 20.0, 10.0);
    at(&mut s, 1.1);
    up(&mut s, 30.0, 10.0);
    let d = v.borrow().expect("ended");
    assert!((d.velocity.x - 200.0).abs() < 1.0, "{d:?}");
    assert!(d.predicted_end_translation.x > d.translation.x);
}

#[test]
fn un_clic_sans_bouger_reste_un_clic_et_un_glisser_l_annule() {
    let l = log();
    let (a, b) = (l.clone(), l.clone());
    let mut s = surface(square(
        Rectangle()
            .on_tap(move || a.borrow_mut().push("tap".into()))
            .gesture(DragGesture::new().on_changed(move |_| b.borrow_mut().push("drag".into()))),
    ));
    down(&mut s, 20.0, 20.0);
    up(&mut s, 21.0, 20.0);
    assert_eq!(*l.borrow(), ["tap"]);
    l.borrow_mut().clear();
    down(&mut s, 20.0, 20.0);
    moved(&mut s, 50.0, 20.0);
    up(&mut s, 50.0, 20.0);
    assert_eq!(*l.borrow(), ["drag", "drag"], "no tap after a drag");
}

#[test]
fn le_double_clic_et_sa_position() {
    let l = log();
    let a = l.clone();
    let mut s = surface(square(Rectangle().gesture(
        SpatialTapGesture::new().count(2).on_ended(move |v| {
            a.borrow_mut()
                .push(format!("{} at {} {}", v.count, v.location.x, v.location.y))
        }),
    )));
    at(&mut s, 1.0);
    down(&mut s, 30.0, 40.0);
    up(&mut s, 30.0, 40.0);
    assert!(l.borrow().is_empty());
    at(&mut s, 1.2);
    down(&mut s, 31.0, 40.0);
    up(&mut s, 31.0, 40.0);
    assert_eq!(*l.borrow(), ["2 at 31 40"]);
    // Too slow: two single clicks.
    at(&mut s, 3.0);
    down(&mut s, 30.0, 40.0);
    up(&mut s, 30.0, 40.0);
    at(&mut s, 4.0);
    down(&mut s, 30.0, 40.0);
    up(&mut s, 30.0, 40.0);
    assert_eq!(l.borrow().len(), 1);
}

#[test]
fn un_bouton_garde_son_clic() {
    let l = log();
    let (a, b) = (l.clone(), l.clone());
    let mut s = surface(square(
        VStack![Button("OK", move || a.borrow_mut().push("button".into()))]
            .frame(100, 100)
            .gesture(
                DragGesture::new()
                    .minimum_distance(0.0)
                    .on_changed(move |_| b.borrow_mut().push("drag".into())),
            ),
    ));
    let r = s.rects_of("Button")[0];
    let c = r.center();
    down(&mut s, c.x, c.y);
    up(&mut s, c.x, c.y);
    assert_eq!(*l.borrow(), ["button"]);
    // Next to the button, the drag.
    down(&mut s, 2.0, 2.0);
    assert_eq!(l.borrow().last().map(String::as_str), Some("drag"));
}

#[test]
fn le_geste_du_parent_en_priorite() {
    let l = log();
    let (a, b) = (l.clone(), l.clone());
    let child =
        Rectangle().gesture(DragGesture::new().on_changed(move |_| a.borrow_mut().push("child".into())));
    let mut s = surface(square(VStack![child].high_priority_gesture(
        DragGesture::new().on_changed(move |_| b.borrow_mut().push("parent".into())),
    )));
    down(&mut s, 20.0, 20.0);
    moved(&mut s, 60.0, 20.0);
    up(&mut s, 60.0, 20.0);
    assert_eq!(*l.borrow(), ["parent", "parent"]);
}

#[test]
fn un_geste_simultane_suit_aussi() {
    let l = log();
    let (a, b) = (l.clone(), l.clone());
    let mut s = surface(square(
        Rectangle()
            .gesture(DragGesture::new().on_ended(move |_| a.borrow_mut().push("drag".into())))
            .simultaneous_gesture(DragGesture::new().on_ended(move |_| b.borrow_mut().push("also".into()))),
    ));
    down(&mut s, 20.0, 20.0);
    moved(&mut s, 60.0, 20.0);
    up(&mut s, 60.0, 20.0);
    assert_eq!(*l.borrow(), ["drag", "also"]);
}

#[test]
fn le_survol() {
    let l = log();
    let (a, b) = (l.clone(), l.clone());
    let mut s = surface(square(
        Text("survol")
            .frame(100, 100)
            .on_hover(move |inside| a.borrow_mut().push(format!("hover {inside}")))
            .on_continuous_hover(move |p| b.borrow_mut().push(format!("{:?}", p.location().map(|p| p.x)))),
    ));
    moved(&mut s, 200.0, 200.0);
    assert!(l.borrow().is_empty());
    moved(&mut s, 10.0, 10.0);
    moved(&mut s, 12.0, 10.0);
    moved(&mut s, 200.0, 10.0);
    assert_eq!(
        *l.borrow(),
        ["Some(10.0)", "hover true", "Some(12.0)", "None", "hover false"],
    );
    l.borrow_mut().clear();
    moved(&mut s, 10.0, 10.0);
    s.handle(InputEvent::PointerLeft);
    assert_eq!(l.borrow().last().map(String::as_str), Some("hover false"));
}

#[test]
fn la_molette_sur_une_vue() {
    let l = log();
    let a = l.clone();
    let mut s = surface(square(Rectangle().on_scroll_wheel(move |w| {
        a.borrow_mut().push(format!("{} at {}", w.delta.y, w.location.x))
    })));
    s.handle(InputEvent::Scroll {
        position: Point::new(30.0, 30.0),
        delta: Vector::new(0.0, 12.0),
        phase: ScrollPhase::Wheel,
    });
    assert_eq!(*l.borrow(), ["12 at 30"]);
}

#[test]
fn le_pincement() {
    let l = log();
    let (a, b) = (l.clone(), l.clone());
    let mut s = surface(square(
        Rectangle().gesture(
            MagnifyGesture::new()
                .on_changed(move |m| a.borrow_mut().push(format!("{:.2}", m.magnification)))
                .on_ended(move |m| b.borrow_mut().push(format!("end {:.2}", m.magnification))),
        ),
    ));
    let pinch = |s: &mut Surface, delta: f32, phase| {
        s.handle(InputEvent::Magnify {
            position: Point::new(50.0, 50.0),
            delta,
            phase,
        });
    };
    pinch(&mut s, 0.0, ScrollPhase::Began);
    pinch(&mut s, 0.5, ScrollPhase::Changed);
    pinch(&mut s, 1.0, ScrollPhase::Changed);
    pinch(&mut s, 0.0, ScrollPhase::Ended);
    assert_eq!(*l.borrow(), ["1.00", "1.50", "3.00", "end 3.00"]);
}

#[test]
fn le_rectangle_d_une_vue_quand_il_change() {
    let l = log();
    let a = l.clone();
    let mut s = surface(
        Rectangle().on_geometry_change(move |r| a.borrow_mut().push(format!("{} {}", r.width(), r.height()))),
    );
    s.resize(Size::new(200.0, 100.0), 1.0);
    s.frame();
    s.frame();
    assert_eq!(*l.borrow(), ["400 300", "200 100"]);
}

#[test]
fn la_zone_de_clic() {
    let l = log();
    let (a, b) = (l.clone(), l.clone());
    // `allows_hit_testing(false)`: the click goes through to the view behind.
    let mut s = surface(square(
        ZStack![
            Rectangle().on_tap(move || a.borrow_mut().push("behind".into())),
            Rectangle()
                .on_tap(move || b.borrow_mut().push("front".into()))
                .allows_hit_testing(false),
        ]
        .frame(100, 100),
    ));
    down(&mut s, 20.0, 20.0);
    up(&mut s, 20.0, 20.0);
    assert_eq!(*l.borrow(), ["behind"]);

    // `content_shape`: the gap between two texts takes the click.
    let l = log();
    let c = l.clone();
    let mut s = surface(square(
        VStack![spacing: 60; Text("a"), Text("b")]
            .content_shape(Shape::Rectangle)
            .gesture(SpatialTapGesture::new().on_ended(move |_| c.borrow_mut().push("tap".into()))),
    ));
    let gap = s.rects_of("Text")[0].max_y() + 30.0;
    let x = s.rects_of("Text")[0].center().x;
    down(&mut s, x, gap);
    up(&mut s, x, gap);
    assert_eq!(*l.borrow(), ["tap"]);
}

/// `.offset`, `.scale_effect` and `.rotation_effect`: a view takes the pointer where it is drawn, as SwiftUI.
#[test]
fn a_moved_view_takes_the_pointer_where_it_shows() {
    let l = log();
    let square = |name: &'static str, l: &Log| {
        let (tap, hover) = (l.clone(), l.clone());
        Rectangle()
            .fill(Color::Gray)
            .frame(40, 40)
            .gesture(SpatialTapGesture::new().on_ended(move |_| tap.borrow_mut().push(format!("tap {name}"))))
            .on_hover(move |i| hover.borrow_mut().push(format!("hover {name} {i}")))
    };
    // The window is 400 × 300: each square is in the middle, then moved.
    let mut s = surface(ZStack![
        square("offset", &l).offset(100.0, -50.0),
        square("scaled", &l).scale_effect(0.5).offset(-100.0, 0.0),
        square("turned", &l).offset(50.0, 0.0).rotation_effect(90.0),
    ]);
    let mut tap = |x: f32, y: f32| {
        l.borrow_mut().clear();
        moved(&mut s, x, y);
        down(&mut s, x, y);
        up(&mut s, x, y);
        l.borrow_mut().retain(|e| !e.ends_with("false"));
        l.borrow().join(", ")
    };
    assert_eq!(tap(200.0, 150.0), "");
    assert_eq!(tap(300.0, 100.0), "hover offset true, tap offset");
    assert_eq!(tap(108.0, 150.0), "hover scaled true, tap scaled");
    assert_eq!(tap(85.0, 150.0), "");
    assert_eq!(tap(200.0, 200.0), "hover turned true, tap turned");
}

/// A drag that moves its own view reads steady coordinates, and a button that moves away under the press
/// still answers.
#[test]
fn a_drag_moves_its_own_view() {
    let l = log();
    let out = l.clone();
    let mut s = surface(component(move || {
        let x = State::new(0.0_f32);
        let out = out.clone();
        Rectangle()
            .fill(Color::Gray)
            .frame(40, 40)
            .gesture(DragGesture::new().minimum_distance(0.0).on_changed(move |v| {
                out.borrow_mut().push(format!("{:.0}", v.translation.x));
                x.set(v.translation.x);
            }))
            .offset(x.get(), 0.0)
    }));
    down(&mut s, 200.0, 150.0);
    for x in [210.0, 220.0, 230.0] {
        moved(&mut s, x, 150.0);
        s.frame();
    }
    up(&mut s, 230.0, 150.0);
    assert_eq!(*l.borrow(), ["0", "10", "20", "30", "30"]);
}

/// A screen reader finds a moved button where it shows, and presses it there.
#[test]
fn a_moved_button_is_pressed_by_a_screen_reader() {
    use veka_ui::access::accesskit::{Action, ActionRequest, Role, TreeId};
    let l = log();
    let tap = l.clone();
    let mut s = surface(Button("Add", move || tap.borrow_mut().push("add".into())).offset(120.0, 40.0));
    let place = s.rects_of("Button")[0];
    let tree = s.accessibility_update();
    let (id, node) = tree.nodes.iter().find(|(_, n)| n.role() == Role::Button).unwrap();
    assert_eq!(node.bounds().unwrap().x0, f64::from(place.x() + 120.0));
    s.perform_accessibility_action(ActionRequest {
        action: Action::Click,
        target_tree: TreeId::ROOT,
        target_node: *id,
        data: None,
    });
    assert_eq!(*l.borrow(), ["add"]);
}

/// A drawing with `.allows_hit_testing(false)` lets the hover through, modifiers around it or not, as clicks.
#[test]
fn hover_goes_through_what_takes_no_pointer() {
    let l = log();
    let h = l.clone();
    let mut s = surface(ZStack![
        Rectangle()
            .fill(Color::Gray)
            .frame(60, 60)
            .on_hover(move |i| h.borrow_mut().push(format!("{i}"))),
        Rectangle()
            .fill(Color::Blue)
            .frame(200, 200)
            .allows_hit_testing(false)
            .opacity(0.5)
            .padding(10),
    ]);
    moved(&mut s, 200.0, 150.0);
    assert_eq!(*l.borrow(), ["true"]);
    moved(&mut s, 120.0, 150.0);
    assert_eq!(*l.borrow(), ["true", "false"]);
}

fn hold(s: &mut Surface, t: f64) {
    at(s, t);
    s.frame();
}

fn long_press(l: &Log) -> Element {
    let (a, b, c) = (l.clone(), l.clone(), l.clone());
    Rectangle()
        .on_tap(move || c.borrow_mut().push("tap".into()))
        .gesture(
            LongPressGesture::new()
                .on_changed(move |held| a.borrow_mut().push(format!("held {held}")))
                .on_ended(move |v| {
                    b.borrow_mut()
                        .push(format!("long {} {}", v.location.x, v.location.y))
                }),
        )
}

#[test]
fn a_long_press_is_recognized_while_held_and_cancels_the_tap() {
    let l = log();
    let mut s = surface(square(long_press(&l)));
    at(&mut s, 1.0);
    down(&mut s, 20.0, 30.0);
    hold(&mut s, 1.3);
    assert_eq!(*l.borrow(), ["held true"]);
    hold(&mut s, 1.55);
    assert_eq!(*l.borrow(), ["held true", "held false", "long 20 30"]);
    up(&mut s, 20.0, 30.0);
    hold(&mut s, 2.0);
    assert_eq!(l.borrow().len(), 3, "{:?}", l.borrow());
    assert!(!s.needs_frame_now(), "nothing left to wait for");
}

#[test]
fn a_short_or_moved_press_is_not_long() {
    let l = log();
    let mut s = surface(square(long_press(&l)));
    at(&mut s, 1.0);
    down(&mut s, 20.0, 30.0);
    hold(&mut s, 1.2);
    up(&mut s, 20.0, 30.0);
    hold(&mut s, 2.0);
    assert_eq!(*l.borrow(), ["held true", "tap", "held false"]);
    l.borrow_mut().clear();
    down(&mut s, 20.0, 30.0);
    hold(&mut s, 2.2);
    moved(&mut s, 60.0, 30.0);
    hold(&mut s, 3.0);
    assert_eq!(*l.borrow(), ["held true", "held false"]);
}

#[test]
fn a_turn_and_a_pinch_share_the_same_fingers() {
    let l = log();
    let (a, b, c) = (l.clone(), l.clone(), l.clone());
    let mut s = surface(square(
        Rectangle()
            .gesture(
                RotateGesture::new()
                    .on_changed(move |v| a.borrow_mut().push(format!("turn {}", v.rotation)))
                    .on_ended(move |v| b.borrow_mut().push(format!("turned {}", v.rotation))),
            )
            .gesture(
                MagnifyGesture::new()
                    .on_changed(move |v| c.borrow_mut().push(format!("zoom {}", v.magnification))),
            ),
    ));
    let position = Point::new(50.0, 50.0);
    for (turn, pinch, phase) in [
        (0.0, 0.0, ScrollPhase::Began),
        (30.0, 0.5, ScrollPhase::Changed),
        (-10.0, 0.0, ScrollPhase::Changed),
        (0.0, 0.0, ScrollPhase::Ended),
    ] {
        s.handle(InputEvent::Rotate {
            position,
            delta: turn,
            phase,
        });
        if pinch != 0.0 {
            s.handle(InputEvent::Magnify {
                position,
                delta: pinch,
                phase,
            });
        }
    }
    assert_eq!(
        *l.borrow(),
        ["turn 0", "turn 30", "zoom 1.5", "turn 20", "turned 20"]
    );
}
