//! Experimental: Abstract Waves on custom views, after SwiftUI's "Applying Liquid Glass to custom views":
//! unions, shapes that morph in and out of their neighbours, and matter that stretches under a press.

use std::cell::Cell;
use std::rc::Rc;

use veka_foundation::Instant;
use veka_graphics::{BackdropEffect, DrawCommand, Shape};
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

const SIZE: Size = Size::new(600.0, 300.0);

fn at(s: &mut Surface, seconds: f64) {
    s.frame_at(Instant::from_nanos((seconds * 1e9) as u64));
}

fn open(view: impl View + 'static) -> Surface {
    let mut s = Surface::new(view);
    s.resize(SIZE, 1.0);
    at(&mut s, 10.0);
    at(&mut s, 10.0);
    s
}

/// The Abstract Waves surfaces drawn: their shapes, and the opacity of the layers around them.
fn matter(s: &Surface) -> Vec<(Vec<Rect>, f32)> {
    let mut layers = vec![1.0f32];
    let mut out = Vec::new();
    for c in &s.draw_list().commands {
        match c {
            DrawCommand::PushLayer { opacity } => layers.push(layers.last().unwrap() * opacity),
            DrawCommand::PopLayer => {
                layers.pop();
            }
            DrawCommand::Backdrop {
                shape,
                rect,
                effect: BackdropEffect::Material(m),
            } => out.push((
                m.shapes_or(*shape, *rect).iter().map(|s| s.rect).collect(),
                *layers.last().unwrap(),
            )),
            _ => {}
        }
    }
    out
}

/// The shapes of the only surface drawn.
fn shapes(s: &Surface) -> Vec<Rect> {
    let m = matter(s);
    assert_eq!(m.len(), 1, "one surface: {m:?}");
    m.into_iter().next().unwrap().0
}

/// Still matter: only the shapes' own motion asks for frames.
fn still() -> AbstractWaves {
    Material::abstract_waves().speed(0.0)
}

fn dot() -> Element {
    Text("").frame(80, 80).material(still().shape(Shape::Circle))
}

fn row(spacing: f32, items: Vec<Element>) -> Element {
    veka_ui::views::stack(veka_ui::Axis::Horizontal, Some(spacing), items)
}

fn close(a: Rect, b: Rect) -> bool {
    (a.x() - b.x()).abs() < 0.5
        && (a.y() - b.y()).abs() < 0.5
        && (a.width() - b.width()).abs() < 0.5
        && (a.height() - b.height()).abs() < 0.5
}

// ------------------------------------------------------------------ Union

#[test]
fn views_with_the_same_union_id_are_one_shape() {
    let s = open(component(|| {
        row(
            20.0,
            vec![
                dot().material_union("weather"),
                dot().material_union("weather"),
                dot().material_union("night"),
                dot(),
            ],
        )
        .material_group(8.0, still())
    }));
    let got = shapes(&s);
    assert_eq!(got.len(), 3, "{got:?}");
    // The bounding box of the two views, as one shape.
    assert!(
        (got[0].width() - 180.0).abs() < 0.5 && (got[0].height() - 80.0).abs() < 0.5,
        "{got:?}"
    );
    assert!((got[1].width() - 80.0).abs() < 0.5);
}

/// The kinds of shape of the only surface drawn.
fn kinds(s: &Surface) -> Vec<Shape> {
    s.draw_list()
        .commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Backdrop {
                shape,
                rect,
                effect: BackdropEffect::Material(m),
            } => Some(
                m.shapes_or(*shape, *rect)
                    .iter()
                    .map(|s| s.shape)
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        })
        .flatten()
        .collect()
}

#[test]
fn a_union_of_circles_is_a_capsule_around_them() {
    let s = open(component(|| {
        row(20.0, vec![dot(), dot()])
            .material_union("tools")
            .material_group(8.0, still())
    }));
    // A circle in the two views' box would only cover its middle.
    assert_eq!(kinds(&s), [Shape::Capsule]);
}

#[test]
fn a_union_around_a_whole_row_joins_its_views() {
    let s = open(component(|| {
        row(20.0, vec![dot(), dot()])
            .material_union("tools")
            .material_group(8.0, still())
    }));
    assert_eq!(shapes(&s).len(), 1);
}

// ------------------------------------------------------------------ Morph

/// The rectangle the only surface is drawn in.
fn drawn_in(s: &Surface) -> Rect {
    s.draw_list()
        .commands
        .iter()
        .find_map(|c| match c {
            DrawCommand::Backdrop {
                rect,
                effect: BackdropEffect::Material(_),
                ..
            } => Some(*rect),
            _ => None,
        })
        .expect("a surface")
}

thread_local! {
    static SHOWN: Cell<Option<State<bool>>> = const { Cell::new(None) };
}

fn shown() -> State<bool> {
    SHOWN.with(|c| c.get()).unwrap()
}

/// A pencil, and an eraser that comes and goes: `group` points of container spacing, 40 between them.
fn morphing(group: f32, eraser: impl Fn() -> Element + 'static) -> Element {
    let eraser = Rc::new(eraser);
    component(move || {
        let open = State::new(false);
        SHOWN.with(|c| c.set(Some(open)));
        let mut items = vec![dot().material_id("pencil")];
        if open.get() {
            items.push(eraser());
        }
        row(40.0, items).material_group(group, still())
    })
}

fn toggle(s: &mut Surface, open: bool, now: f64) {
    with_animation(Animation::linear(1.0), || shown().set(open));
    at(s, now);
}

#[test]
fn a_view_within_the_spacing_morphs_out_of_its_neighbour_and_back() {
    let mut s = open(morphing(40.0, || dot().material_id("eraser")));
    assert_eq!(shapes(&s).len(), 1);

    toggle(&mut s, true, 10.0);
    at(&mut s, 10.02);
    let start = shapes(&s);
    assert_eq!(start.len(), 2, "{start:?}");
    // It starts small, inside the pencil (which is on its way to its new place).
    assert!(start[1].width() < 20.0, "{start:?}");
    assert!(start[0].contains(start[1].center()), "{start:?}");

    at(&mut s, 10.5);
    let half = shapes(&s);
    assert!(half[1].width() > 30.0 && half[1].width() < 60.0, "{half:?}");
    // Fusing drops bulge beyond their boxes, by up to a quarter of the smoothness: it is not cut off.
    let (around, pencil) = (drawn_in(&s), half[0]);
    assert!(
        around.y() <= pencil.y() - 10.0 && around.x() <= pencil.x() - 10.0,
        "{around:?} {pencil:?}"
    );
    assert!(
        half[1].center().x > half[0].center().x && half[1].center().x < 360.0,
        "{half:?}"
    );

    at(&mut s, 11.0);
    at(&mut s, 11.1);
    let end = shapes(&s);
    assert!(close(end[0], Rect::new(200.0, 110.0, 80.0, 80.0)), "{end:?}");
    assert!(close(end[1], Rect::new(320.0, 110.0, 80.0, 80.0)), "{end:?}");

    // Back into the pencil.
    toggle(&mut s, false, 12.0);
    at(&mut s, 12.9);
    let leaving = shapes(&s);
    assert_eq!(leaving.len(), 2);
    assert!(leaving[1].width() < 20.0, "{leaving:?}");
    assert!(leaving[0].contains(leaving[1].center()), "{leaving:?}");
    at(&mut s, 13.1);
    assert_eq!(shapes(&s).len(), 1);
    assert!(!s.is_animating());
}

#[test]
fn a_view_without_an_id_keeps_its_full_shape() {
    let mut s = open(morphing(40.0, dot));
    toggle(&mut s, true, 10.0);
    at(&mut s, 10.02);
    let got = shapes(&s);
    assert_eq!(got.len(), 2);
    assert!((got[1].width() - 80.0).abs() < 0.5, "as before: {got:?}");
}

#[test]
fn a_group_without_marks_is_drawn_as_before() {
    let s = open(component(|| {
        row(40.0, vec![dot(), dot()]).material_group(40.0, still())
    }));
    let got = shapes(&s);
    assert!(close(drawn_in(&s), got[0].union(&got[1])), "{:?}", drawn_in(&s));
}

#[test]
fn the_identity_transition_does_not_morph() {
    let mut s = open(morphing(40.0, || {
        dot()
            .material_id("eraser")
            .material_transition(MaterialTransition::Identity)
    }));
    toggle(&mut s, true, 10.0);
    at(&mut s, 10.02);
    assert!((shapes(&s)[1].width() - 80.0).abs() < 0.5);
}

#[test]
fn a_view_beyond_the_spacing_materializes_on_its_own() {
    let mut s = open(morphing(10.0, || dot().material_id("eraser")));
    toggle(&mut s, true, 10.0);
    at(&mut s, 10.5);
    let got = matter(&s);
    assert_eq!(
        got.len(),
        2,
        "the group, then the surface that materializes: {got:?}"
    );
    assert_eq!(got[0].0.len(), 1);
    assert_eq!(got[0].1, 1.0);
    let (rects, opacity) = &got[1];
    assert!((opacity - 0.5).abs() < 0.01, "{opacity}");
    // In place (on its way with the row), only a little smaller.
    assert!(rects[0].width() > 70.0 && rects[0].width() < 80.0, "{rects:?}");
    assert!((rects[0].center().x - 390.0).abs() < 1.0, "{rects:?}");
    at(&mut s, 11.0);
    at(&mut s, 11.1);
    assert_eq!(shapes(&s).len(), 2, "at rest, both are in the group");
}

#[test]
fn materialize_can_be_asked_for_within_the_spacing() {
    let mut s = open(morphing(40.0, || {
        dot()
            .material_id("eraser")
            .material_transition(MaterialTransition::Materialize)
    }));
    toggle(&mut s, true, 10.0);
    at(&mut s, 10.5);
    assert_eq!(matter(&s).len(), 2);
}

#[test]
fn a_view_that_changes_branch_keeps_its_shape_through_its_id() {
    // The same id leaves on the right and enters on the left: the shape travels from one to the other.
    let mut s = open(component(|| {
        let moved = State::new(false);
        SHOWN.with(|c| c.set(Some(moved)));
        let tool = || dot().material_id("tool");
        let items = if moved.get() {
            vec![tool(), Spacer(), Text("").frame(10, 10)]
        } else {
            vec![Text("").frame(10, 10), Spacer(), row(0.0, vec![tool()])]
        };
        row(0.0, items).frame(500, 100).material_group(8.0, still())
    }));
    let before = shapes(&s)[0];
    toggle(&mut s, true, 10.0);
    at(&mut s, 10.5);
    let half = shapes(&s);
    assert_eq!(half.len(), 1, "one shape on its way: {half:?}");
    assert!(
        half[0].x() < before.x() - 100.0 && half[0].x() > 150.0,
        "{half:?}"
    );
}

#[test]
fn a_view_grows_out_of_the_near_end_of_a_wide_neighbour() {
    let mut s = open(component(|| {
        let open = State::new(false);
        SHOWN.with(|c| c.set(Some(open)));
        let bar = Text("")
            .frame(300, 80)
            .material(still().shape(Shape::Capsule))
            .material_id("bar");
        let mut items = vec![bar];
        if open.get() {
            items.push(dot().material_id("eraser"));
        }
        row(20.0, items).material_group(40.0, still())
    }));
    toggle(&mut s, true, 10.0);
    at(&mut s, 10.02);
    let got = shapes(&s);
    let (bar, drop) = (got[0], got[1]);
    assert!(bar.contains(drop.center()), "{got:?}");
    // From the middle of the bar, it would cross half of it before it shows.
    assert!(bar.max_x() - drop.center().x < 45.0, "{got:?}");
}

#[test]
fn a_shape_handed_over_changes_its_corners_on_the_way() {
    let mut s = open(component(|| {
        let other = State::new(false);
        SHOWN.with(|c| c.set(Some(other)));
        let card = |r: f32| {
            Text("")
                .frame(80, 80)
                .material(still().shape(Shape::RoundedRectangle(veka_graphics::CornerRadii::all(r))))
        };
        let tool = if other.get() {
            card(10.0).material_id("tool").opacity(1.0)
        } else {
            dot().material_id("tool")
        };
        row(40.0, vec![tool]).material_group(40.0, still())
    }));
    toggle(&mut s, true, 10.0);
    at(&mut s, 10.5);
    let [Shape::RoundedRectangle(r)] = kinds(&s)[..] else {
        panic!("{:?}", kinds(&s));
    };
    // Half way from the circle (40) to the card (10).
    assert!((r.top_left - 25.0).abs() < 1.0, "{r:?}");
    at(&mut s, 11.1);
    assert_eq!(
        kinds(&s),
        [Shape::RoundedRectangle(veka_graphics::CornerRadii::all(10.0))]
    );
}

#[test]
fn a_group_draws_all_its_views_however_many() {
    let small = || Text("").frame(30, 30).material(still().shape(Shape::Circle));
    let s = open(component(move || {
        // Five pairs: the views of a pair fuse, the pairs are apart.
        let pairs = (0..5)
            .map(|_| row(4.0, vec![small(), small()]))
            .collect::<Vec<_>>();
        row(30.0, pairs).material_group(8.0, still())
    }));
    let got = matter(&s);
    assert_eq!(got.iter().map(|(r, _)| r.len()).sum::<usize>(), 10, "{got:?}");
    // No pair is cut in two surfaces, which would not fuse.
    assert!(got.iter().all(|(r, _)| r.len() % 2 == 0), "{got:?}");
}

#[test]
fn a_view_replaced_in_place_keeps_its_shape() {
    // Another view with the same id, in the same place: its content changes, not its shape.
    let mut s = open(component(|| {
        let other = State::new(false);
        SHOWN.with(|c| c.set(Some(other)));
        let tool = dot().material_id("tool");
        let tool = if other.get() { tool.opacity(1.0) } else { tool };
        row(40.0, vec![dot().material_id("pencil"), tool]).material_group(40.0, still())
    }));
    toggle(&mut s, true, 10.0);
    at(&mut s, 10.02);
    let got = shapes(&s);
    assert_eq!(got.len(), 2, "{got:?}");
    assert!((got[1].width() - 80.0).abs() < 0.5, "{got:?}");
    assert!((got[1].x() - 320.0).abs() < 0.5, "{got:?}");
}

#[test]
fn reduce_motion_fades_without_moving_the_shapes() {
    let mut s = open(morphing(40.0, || dot().material_id("eraser")));
    s.set_reduce_motion(true);
    at(&mut s, 10.0);
    toggle(&mut s, true, 10.0);
    at(&mut s, 10.5);
    let got = matter(&s);
    assert_eq!(got.len(), 2, "{got:?}");
    assert!((got[1].0[0].width() - 80.0).abs() < 0.5, "not scaled: {got:?}");
    assert!((got[1].1 - 0.5).abs() < 0.01);
}

#[test]
fn with_reduced_motion_a_leaving_shape_never_fades_over_the_one_in_its_place() {
    let mut s = open(morphing(40.0, || dot().material_id("eraser")));
    s.set_reduce_motion(true);
    at(&mut s, 10.0);
    toggle(&mut s, true, 10.0);
    at(&mut s, 12.0);
    let both = shapes(&s);
    assert_eq!(both.len(), 2, "{both:?}");
    // The row is centered: the pencil comes back at once over the place of the eraser.
    toggle(&mut s, false, 12.0);
    at(&mut s, 12.1);
    let left = shapes(&s);
    assert_eq!(left.len(), 1, "{left:?}");
    assert!(left[0].max_x() > both[1].x(), "{both:?} {left:?}");
}

// ------------------------------------------------------------------ Elastic

fn press(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerMoved { position: p });
    s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
}

fn release(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerUp {
        position: p,
        button: PointerButton::Primary,
    });
}

fn frames(s: &mut Surface, from: f64, n: usize) -> f64 {
    let mut t = from;
    for _ in 0..n {
        t += 1.0 / 60.0;
        at(s, t);
    }
    t
}

fn pad(elastic: bool) -> Element {
    Text("Hold").frame(120, 60).material(still().elastic(elastic))
}

#[test]
fn an_elastic_view_stretches_toward_the_pointer_then_comes_back() {
    let mut s = open(component(|| pad(true)));
    let rest = shapes(&s)[0];
    press(&mut s, Point::new(300.0, 150.0));
    s.handle(InputEvent::PointerMoved {
        position: Point::new(460.0, 150.0),
    });
    let t = frames(&mut s, 10.0, 60);
    let held = shapes(&s)[0];
    assert!(
        held.width() > rest.width() + 4.0,
        "swollen and stretched: {held:?}"
    );
    assert!(
        held.center().x > rest.center().x + 1.0,
        "toward the pointer: {held:?}"
    );
    release(&mut s, Point::new(460.0, 150.0));
    frames(&mut s, t, 240);
    assert!(close(shapes(&s)[0], rest), "{:?}", shapes(&s));
    assert!(!s.needs_frame(), "still at rest");
}

/// The shape of `view`, at rest and held with the pointer pulled `(dx, dy)` from its middle.
fn pulled(view: fn() -> Element, dx: f32, dy: f32) -> (Rect, Rect) {
    let mut s = open(component(view));
    let rest = shapes(&s)[0];
    press(&mut s, rest.center());
    s.handle(InputEvent::PointerMoved {
        position: Point::new(rest.center().x + dx, rest.center().y + dy),
    });
    frames(&mut s, 10.0, 90);
    (rest, shapes(&s)[0])
}

/// How far pressing alone swells each side.
const SWELL: f32 = 4.0;

#[test]
fn the_side_near_the_pointer_reaches_out_and_the_far_side_holds() {
    let (rest, held) = pulled(|| pad(true), 150.0, 0.0);
    assert!(
        (held.x() + held.width()) > (rest.x() + rest.width()) + SWELL + 7.0,
        "reaching out: {held:?}"
    );
    assert!((held.x() - (rest.x() - SWELL)).abs() < 1.0, "holding: {held:?}");
}

#[test]
fn a_diagonal_pull_reaches_out_on_both_axes() {
    let (rest, held) = pulled(|| pad(true), 90.0, -50.0);
    assert!(
        (held.x() + held.width()) > (rest.x() + rest.width()) + SWELL + 6.0,
        "to the right: {held:?}"
    );
    assert!(held.y() < rest.y() - SWELL - 3.0, "and up: {held:?}");
    assert!(
        (held.x() - (rest.x() - SWELL)).abs() < 1.0,
        "the left side holds: {held:?}"
    );
    assert!(
        ((held.y() + held.height()) - ((rest.y() + rest.height()) + SWELL)).abs() < 1.0,
        "the bottom holds: {held:?}"
    );
}

#[test]
fn a_large_card_stays_sober_however_far_it_is_pulled() {
    fn card() -> Element {
        Text("Card").frame(560, 70).material(still().elastic(true))
    }
    for (dx, dy) in [(900.0, 0.0), (-900.0, 0.0), (0.0, 700.0), (900.0, -700.0)] {
        let (rest, held) = pulled(card, dx, dy);
        // At most 12 pt past the swell on the pulled side, nothing past it on the other.
        let out = SWELL + 12.0;
        assert!(held.x() > rest.x() - out - 0.5, "{dx} {dy}: {held:?}");
        assert!(
            (held.x() + held.width()) < (rest.x() + rest.width()) + out + 0.5,
            "{dx} {dy}: {held:?}"
        );
        assert!(held.y() > rest.y() - out - 0.5, "{dx} {dy}: {held:?}");
        assert!(
            (held.y() + held.height()) < (rest.y() + rest.height()) + out + 0.5,
            "{dx} {dy}: {held:?}"
        );
    }
}

#[test]
fn with_reduced_motion_an_elastic_view_keeps_its_shape() {
    let mut s = open(component(|| pad(true)));
    s.set_reduce_motion(true);
    at(&mut s, 10.0);
    let rest = shapes(&s)[0];
    press(&mut s, Point::new(300.0, 150.0));
    s.handle(InputEvent::PointerMoved {
        position: Point::new(460.0, 150.0),
    });
    frames(&mut s, 10.0, 60);
    assert!(close(shapes(&s)[0], rest), "{:?}", shapes(&s));
}

#[test]
fn a_view_is_not_elastic_unless_asked() {
    let mut s = open(component(|| pad(false)));
    let rest = shapes(&s)[0];
    press(&mut s, Point::new(300.0, 150.0));
    frames(&mut s, 10.0, 30);
    assert!(close(shapes(&s)[0], rest));
}

#[test]
fn an_elastic_member_of_a_group_deforms_its_shape() {
    let mut s = open(component(|| {
        row(40.0, vec![pad(true), dot()]).material_group(8.0, still())
    }));
    let rest = shapes(&s);
    press(&mut s, rest[0].center());
    frames(&mut s, 10.0, 60);
    let held = shapes(&s);
    assert!(held[0].width() > rest[0].width() + 2.0, "{held:?}");
    assert!(close(held[1], rest[1]), "the other one holds: {held:?}");
}

#[test]
fn taps_still_reach_the_view_around_or_inside_an_elastic_surface() {
    let taps = Rc::new(Cell::new(0));
    let (outside, inside) = (taps.clone(), taps.clone());
    let mut s = open(component(move || {
        let (outside, inside) = (outside.clone(), inside.clone());
        row(
            40.0,
            vec![
                pad(true).on_tap(move || outside.set(outside.get() + 1)),
                Text("")
                    .frame(120, 60)
                    .on_tap(move || inside.set(inside.get() + 10))
                    .material(still().elastic(true)),
            ],
        )
    }));
    let m = matter(&s);
    for surface in &m {
        let p = surface.0[0].center();
        press(&mut s, p);
        release(&mut s, p);
    }
    assert_eq!(taps.get(), 11);
}

#[test]
fn a_press_on_a_button_deforms_the_elastic_view_around_it_and_still_clicks() {
    let clicks = Rc::new(Cell::new(0));
    let counted = clicks.clone();
    let mut s = open(component(move || {
        let counted = counted.clone();
        row(8.0, vec![Button("Run", move || counted.set(counted.get() + 1))])
            .padding(12)
            .material(still().elastic(true))
    }));
    // The view around is drawn first, then the button.
    let around = |s: &Surface| matter(s)[0].0[0];
    let rest = around(&s);
    let button = s.rects_of("Button")[0].center();
    press(&mut s, button);
    s.handle(InputEvent::PointerMoved {
        position: Point::new(button.x + 2.0, button.y),
    });
    let t = frames(&mut s, 10.0, 60);
    let held = around(&s);
    assert!(held.width() > rest.width() + 6.0, "swollen: {held:?}");
    release(&mut s, button);
    frames(&mut s, t, 240);
    assert_eq!(clicks.get(), 1, "the button still clicks");
    assert!(close(around(&s), rest), "{:?}", matter(&s));
}

#[test]
fn an_elastic_view_stops_short_of_the_matter_beside_it() {
    let mut s = open(component(|| {
        row(8.0, vec![pad(true), Text("").frame(120, 60).material(still())])
    }));
    let at_rest = matter(&s);
    let (rest, next) = (at_rest[0].0[0], at_rest[1].0[0]);
    press(&mut s, rest.center());
    s.handle(InputEvent::PointerMoved {
        position: Point::new(rest.center().x + 200.0, rest.center().y),
    });
    frames(&mut s, 10.0, 90);
    let held = matter(&s)[0].0[0];
    assert!(
        held.x() + held.width() < next.x() - 0.5,
        "not touching: {held:?} {next:?}"
    );
    assert!(
        held.x() + held.width() > rest.x() + rest.width() + 6.0,
        "but close: {held:?}"
    );
    // The free sides still give.
    assert!((held.x() - (rest.x() - SWELL)).abs() < 1.0, "{held:?}");
    assert!(held.y() < rest.y() - 2.0, "{held:?}");
}

#[test]
fn an_elastic_view_stops_at_the_window_edge() {
    // 5 pt from the window's left edge.
    let mut s = open(component(|| row(0.0, vec![pad(true), Text("").frame(470, 60)])));
    let rest = shapes(&s)[0];
    assert!((rest.x() - 5.0).abs() < 0.5, "{rest:?}");
    press(&mut s, rest.center());
    s.handle(InputEvent::PointerMoved {
        position: Point::new(rest.center().x - 200.0, rest.center().y),
    });
    frames(&mut s, 10.0, 90);
    let held = shapes(&s)[0];
    assert!(held.x() > 0.5 && held.x() < rest.x() - 3.0, "{held:?}");
}

#[test]
fn an_elastic_view_stops_short_of_a_button_beside_it() {
    let mut s = open(component(|| row(8.0, vec![pad(true), Button("Go", || {})])));
    let rest = matter(&s)[0].0[0];
    let next = s.rects_of("Button")[0];
    press(&mut s, rest.center());
    s.handle(InputEvent::PointerMoved {
        position: Point::new(rest.center().x + 200.0, rest.center().y),
    });
    frames(&mut s, 10.0, 90);
    let held = matter(&s)[0].0[0];
    assert!(
        held.x() + held.width() < next.x() - 0.5,
        "not touching: {held:?} {next:?}"
    );
}

/// The largest move of an edge between two sets of as many shapes.
fn jump(a: &[Rect], b: &[Rect]) -> f32 {
    assert_eq!(a.len(), b.len(), "{a:?} {b:?}");
    a.iter().zip(b).fold(0.0, |most, (a, b)| {
        [
            a.x() - b.x(),
            a.y() - b.y(),
            a.width() - b.width(),
            a.height() - b.height(),
        ]
        .iter()
        .fold(most, |m: f32, d| m.max(d.abs()))
    })
}

#[test]
fn toggled_back_while_leaving_a_shape_grows_again_from_where_it_was() {
    // The view itself, or one around it that carries the transition (as a row of tools).
    let alone: fn() -> Element = || dot().material_id("eraser");
    let in_a_row: fn() -> Element = || row(0.0, vec![dot().material_id("eraser")]);
    for (after, eraser) in [0.1, 0.5, 0.9]
        .into_iter()
        .flat_map(|a| [(a, alone), (a, in_a_row)])
    {
        let mut s = open(morphing(40.0, eraser));
        toggle(&mut s, true, 10.0);
        at(&mut s, 12.0);
        at(&mut s, 12.0);
        let whole = shapes(&s);
        toggle(&mut s, false, 12.0);
        at(&mut s, 12.0 + after);
        let leaving = shapes(&s);
        toggle(&mut s, true, 12.0 + after);
        let mut last = shapes(&s);
        assert!(jump(&leaving, &last) < 1.0, "{after}: {leaving:?} {last:?}");
        for frame in 1..=75 {
            at(&mut s, 12.0 + after + f64::from(frame) / 60.0);
            let now = shapes(&s);
            assert!(
                jump(&last, &now) < 4.0,
                "{after}, frame {frame}: {last:?} {now:?}"
            );
            last = now;
        }
        assert!(jump(&whole, &last) < 0.5, "{after}: {whole:?} {last:?}");
    }
}

#[test]
fn a_neighbour_still_moving_does_not_turn_a_morph_into_a_materialization() {
    // The group's smoothness is the row's spacing: a spring takes the neighbour a little further apart on
    // its way, and toggling again finds it anywhere.
    let mut s = open(morphing(40.0, || dot().material_id("eraser")));
    let mut t = 10.0;
    for (frame, open_it) in (0..240).map(|f| (f, matches!(f, 0 | 60 | 66 | 80).then_some(f % 120 != 60))) {
        if let Some(open_it) = open_it {
            with_animation(Animation::spring(0.55, 0.8), || shown().set(open_it));
        }
        t += 1.0 / 60.0;
        at(&mut s, t);
        assert_eq!(matter(&s).len(), 1, "frame {frame}: {:?}", matter(&s));
    }
}

/// The eraser's width, frame by frame, toggling on the frames of `clicks` (open first).
fn widths(clicks: &[usize], frames: usize) -> Vec<f32> {
    let mut s = open(morphing(40.0, || dot().material_id("eraser")));
    let (mut t, mut open_it) = (10.0, false);
    (0..frames)
        .map(|frame| {
            if clicks.contains(&frame) {
                open_it = !open_it;
                with_animation(Animation::spring(0.55, 0.8), || shown().set(open_it));
            }
            t += 1.0 / 60.0;
            at(&mut s, t);
            let m = matter(&s);
            assert_eq!(m.len(), 1, "frame {frame}: {m:?}");
            assert!(m[0].0.len() <= 2, "frame {frame}: {m:?}");
            m[0].0.get(1).map_or(0.0, |r| r.width())
        })
        .collect()
}

#[test]
fn a_reclick_carries_on_with_the_size_and_speed_of_the_moment() {
    let burst: Vec<usize> = (0..16).map(|i| i * 8).collect();
    let quick: Vec<usize> = (0..30).map(|i| i * 3).collect();
    // Faster than a hand: copies of the shape still leaving must not pile up.
    let every_frame: Vec<usize> = (0..41).collect();
    let cases: [&[usize]; 8] = [
        // Clicked again on the way back.
        &[0, 90, 100],
        &[0, 90, 115],
        &[0, 90, 130],
        // And on the way in.
        &[0, 10],
        &[0, 20],
        &burst,
        &quick,
        &every_frame,
    ];
    for clicks in cases {
        let w = widths(clicks, 240);
        for f in 2..w.len() {
            let (before, after) = (w[f - 1] - w[f - 2], w[f] - w[f - 1]);
            assert!(after.abs() < 10.0, "{clicks:?}, frame {f}: {:?}", &w[f - 2..=f]);
            // The frame after a click goes on as before it (gone, or back from nothing, it has no speed to
            // keep).
            if clicks.contains(&(f - 1)) && w[f - 1] > 12.0 {
                assert!(
                    (after - before).abs() < 2.0,
                    "{clicks:?}, clicked on frame {f}: {:?}",
                    &w[f - 2..=f]
                );
            }
        }
    }
}
