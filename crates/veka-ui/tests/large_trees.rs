//! What keeps a large window fast: only what changed is evaluated and laid out again, and only what shows is
//! drawn. The picture must be the one of a window built at once.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use veka_foundation::{ScrollPhase, Vector};
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

const SIZE: Size = Size::new(400.0, 300.0);

fn surface(view: Element) -> Surface {
    let mut s = Surface::new(view);
    s.resize(SIZE, 1.0);
    s.frame();
    s
}

fn picture(s: &Surface) -> String {
    format!("{:?}", s.draw_list().commands)
}

/// The states of a view, kept by the test to change them.
type Handle<T> = Rc<RefCell<Option<State<T>>>>;

fn column(count: usize, line: impl Fn(usize) -> Element) -> Element {
    veka_ui::views::stack(Axis::Vertical, 8.0, (0..count).map(line).collect())
}

fn color(i: usize) -> Color {
    Color::rgb(i as f32 / 1000.0, 0.25, 0.5)
}

fn line(i: usize) -> Element {
    HStack![
        Text(format!("Line {i}")).font(Font::Headline),
        Spacer(),
        Rectangle().fill(color(i)).frame(40, 20),
    ]
    .padding(4)
}

#[test]
fn a_change_gives_the_picture_of_a_full_layout() {
    let step: Handle<usize> = Rc::default();
    let inner: Handle<usize> = Rc::default();
    let (s1, i1) = (step.clone(), inner.clone());
    let mut s = surface(component(move || {
        let n = State::new(0usize);
        *s1.borrow_mut() = Some(n);
        let n = n.get();
        let i1 = i1.clone();
        let grows = component(move || {
            let n = State::new(0usize);
            *i1.borrow_mut() = Some(n);
            Text("wide ".repeat(n.get())).font(Font::Body)
        });
        VStack![
            Text(format!("{n}")).frame(20 + n as i32 * 10, 20),
            HStack![grows, Text("beside").padding(n as i32)],
            ScrollView![column(50, |i| line(if i == 3 { i + n } else { i }))].opacity(1.0 - n as f32 / 10.0),
            if n.is_multiple_of(2) {
                Text("even").foreground_style(Color::rgb(1.0, 0.0, 0.0))
            } else {
                HStack![Text("odd"), Divider()]
            },
        ]
    }));
    for i in 1..8 {
        // In turn: the view around, the view inside, both.
        if i % 3 != 1 {
            step.borrow().unwrap().set(i);
        }
        if i % 3 != 2 {
            inner.borrow().unwrap().set(i);
        }
        s.frame();
        let changed = picture(&s);
        s.refresh();
        s.frame();
        assert_eq!(changed, picture(&s), "step {i}");
    }
}

#[test]
fn a_view_made_from_the_same_props_is_not_evaluated_again() {
    thread_local!(static ROWS: Cell<usize> = const { Cell::new(0) });
    fn row((i, n): &(usize, usize)) -> Element {
        ROWS.set(ROWS.get() + 1);
        Text(format!("{i}: {n}"))
    }
    let count: Handle<usize> = Rc::default();
    let c = count.clone();
    let mut s = surface(component(move || {
        let n = State::new(0usize);
        *c.borrow_mut() = Some(n);
        let n = n.get();
        column(10, |i| component_with((i, if i == 2 { n } else { 0 }), row))
    }));
    assert_eq!(ROWS.take(), 10);
    count.borrow().unwrap().set(1);
    s.frame();
    assert_eq!(ROWS.take(), 1, "only the row that changed");
    assert_eq!(s.texts()[2], "2: 1");
    // The host says that what the views read may have changed.
    s.refresh();
    s.frame();
    assert_eq!(ROWS.take(), 10);
}

#[test]
fn a_value_of_the_environment_reaches_the_views_made_from_the_same_props() {
    struct Level;
    impl EnvironmentKey for Level {
        type Value = usize;
        fn default_value() -> usize {
            0
        }
        fn same(a: &usize, b: &usize) -> bool {
            a == b
        }
    }
    fn row(_: &()) -> Element {
        component_with((), |_| Text(format!("level {}", Environment::get::<Level>())))
    }
    let level: Handle<usize> = Rc::default();
    let l = level.clone();
    let mut s = surface(component(move || {
        let n = State::new(0usize);
        *l.borrow_mut() = Some(n);
        LazyVStack![ForEach(0..3, |_| component_with((), row))].environment::<Level>(n.get())
    }));
    level.borrow().unwrap().set(4);
    s.frame();
    assert_eq!(s.texts(), ["level 4"; 3]);
}

/// A view that reads something Veka does not watch follows the view around it, through the views between.
#[test]
fn a_view_that_reads_outside_is_evaluated_again() {
    thread_local!(static FILE: Cell<u32> = const { Cell::new(1) });
    fn reader(_: &()) -> Element {
        veka_ui::reads_outside();
        Text(format!("file {}", FILE.get()))
    }
    fn between(_: &()) -> Element {
        VStack![component_with((), reader)]
    }
    let any: Handle<u32> = Rc::default();
    let a = any.clone();
    let mut s = surface(component(move || {
        let n = State::new(0);
        *a.borrow_mut() = Some(n);
        HStack![Text(n.get().to_string()), component_with((), between)]
    }));
    FILE.set(2);
    any.borrow().unwrap().set(1);
    s.frame();
    assert_eq!(s.texts(), ["1", "file 2"]);
}

/// The lines of a long scroll view that show are drawn, the others are not; a shadow or a moved view that
/// comes into view from a line outside is.
#[test]
fn only_what_shows_is_drawn() {
    let long = |extra: fn(usize, Element) -> Element| {
        ScrollView![column(500, |i| extra(
            i,
            Rectangle().fill(color(i)).frame(100, 20)
        ))]
    };
    let drawn = |s: &Surface| {
        let p = picture(s);
        (0..500)
            .filter(|&i| p.contains(&format!("{:?}", color(i))))
            .collect::<Vec<_>>()
    };
    let mut s = surface(long(|_, e| e));
    let all = drawn(&s);
    assert!((0..10).all(|i| all.contains(&i)), "{all:?}");
    assert!(all.len() < 40, "{all:?}");
    for i in 1..120u64 {
        s.handle(InputEvent::Scroll {
            position: Point::new(200.0, 100.0),
            delta: Vector::new(0.0, 50.0),
            phase: ScrollPhase::Wheel,
        });
        s.frame_at(veka_foundation::Instant::from_nanos(i * 16_000_000));
    }
    let down = drawn(&s);
    assert!(down.len() < 40 && !down.contains(&0), "{down:?}");
    // Every line on screen is there.
    let rects = s.rects_of("Rectangle");
    for (i, r) in rects.iter().enumerate() {
        if r.max_y() > 0.0 && r.y() < SIZE.height {
            assert!(down.contains(&i), "line {i} at {r:?} in {down:?}");
        }
    }
    let s = surface(long(
        |i, e| if i == 400 { e.offset(0.0, -400.0 * 28.0) } else { e },
    ));
    assert!(drawn(&s).contains(&400), "moved into view");
}

/// A click reaches a view moved out of the place of what holds it, and not the lines scrolled away.
#[test]
fn a_click_finds_a_view_out_of_its_place() {
    let hits = Rc::new(RefCell::new(Vec::new()));
    let h = hits.clone();
    let mut s = surface(ScrollView![column(200, |i| {
        let h = h.clone();
        let line = Rectangle().frame(100, 20).on_tap(move || h.borrow_mut().push(i));
        HStack![if i == 150 {
            line.offset(150.0, -148.0 * 28.0)
        } else {
            line
        }]
    })]);
    let place = s.rects_of("Rectangle");
    // Where it is drawn: on the third line, beside it.
    let moved = place[2].center() + Vector::new(150.0, 0.0);
    for p in [place[1].center(), moved] {
        let button = PointerButton::Primary;
        s.handle(InputEvent::PointerDown { position: p, button });
        s.handle(InputEvent::PointerUp { position: p, button });
        s.frame();
    }
    assert_eq!(*hits.borrow(), [1, 150]);
}
