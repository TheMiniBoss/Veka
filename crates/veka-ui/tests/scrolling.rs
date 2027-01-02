//! Scrolling (step 10), without a window: wheel, trackpad, momentum, elastic edges, bars, `scroll_to`, the
//! focus that scrolls and nested `ScrollView`s.

use std::cell::Cell;
use std::rc::Rc;

use veka_foundation::Instant;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

/// 50 rows of 40 points (2000 points) in a window of 300 × 200.
fn row_views(n: usize) -> Element {
    let rows = (0..n)
        .map(|i| Text(format!("Ligne {i}")).frame(280, 40).id(i as i64))
        .collect();
    veka_ui::views::stack(Axis::Vertical, Some(0.0), rows)
}

struct T {
    s: Surface,
    t: f64,
}

impl T {
    fn new(view: impl View + 'static) -> T {
        let mut s = Surface::new(view);
        s.resize(Size::new(300.0, 200.0), 1.0);
        let mut t = T { s, t: 1.0 };
        t.frame();
        t
    }

    fn frame(&mut self) {
        self.s.frame_at(Instant::from_nanos((self.t * 1e9) as u64));
    }

    /// Moves the time forward by `secs`, frame by frame (60 per second).
    fn run(&mut self, secs: f64) {
        let end = self.t + secs;
        while self.t < end {
            self.t += 1.0 / 60.0;
            self.frame();
        }
    }

    fn scroll(&mut self, dy: f32, phase: ScrollPhase) {
        self.s.set_now(Instant::from_nanos((self.t * 1e9) as u64));
        self.s.handle(InputEvent::Scroll {
            position: Point::new(150.0, 100.0),
            delta: Vector::new(0.0, dy),
            phase,
        });
    }

    /// The top of the row `i`, on screen.
    fn top(&self, i: usize) -> f32 {
        let rows: Vec<Rect> = self
            .s
            .rects_of("frame")
            .into_iter()
            .filter(|r| r.width() == 280.0 && r.height() == 40.0)
            .collect();
        rows[i].y()
    }

    /// The offset: how far the first row went up.
    fn offset(&self) -> f32 {
        self.s.rects_of("ScrollView")[0].y() - self.top(0)
    }
}

fn list() -> impl View {
    ScrollView![row_views(50)]
}

#[test]
fn the_wheel_glides() {
    let mut t = T::new(component(list));
    assert_eq!(t.offset(), 0.0);
    t.scroll(60.0, ScrollPhase::Wheel);
    t.run(1.0 / 60.0);
    let first = t.offset();
    assert!(
        first > 0.0 && first < 60.0,
        "un cran glisse au lieu de sauter : {first}"
    );
    t.run(0.3);
    assert!((t.offset() - 60.0).abs() < 0.5, "{}", t.offset());
    assert!(!t.s.is_animating() || t.s.needs_frame());
}

#[test]
fn notches_close_together_add_up() {
    let mut t = T::new(component(list));
    for _ in 0..3 {
        t.scroll(60.0, ScrollPhase::Wheel);
        t.run(0.03);
    }
    t.run(0.5);
    assert!((t.offset() - 180.0).abs() < 0.5, "{}", t.offset());
}

#[test]
fn the_wheel_stops_at_the_end_and_bounces() {
    let mut t = T::new(component(list));
    // Upwards, at the start already: a small bounce, then back to 0.
    t.scroll(-60.0, ScrollPhase::Wheel);
    t.run(0.05);
    assert!(t.offset() < 0.0, "le contenu dépasse un peu : {}", t.offset());
    t.run(1.0);
    assert_eq!(t.offset(), 0.0);
    // At the very bottom: never further than the end once stopped.
    for _ in 0..60 {
        t.scroll(100.0, ScrollPhase::Wheel);
        t.run(0.02);
    }
    t.run(1.5);
    assert!((t.offset() - 1800.0).abs() < 0.5, "{}", t.offset());
}

#[test]
fn the_touchpad_follows_the_finger_then_momentum_goes_on() {
    let mut t = T::new(component(list));
    t.scroll(0.0, ScrollPhase::Began);
    for _ in 0..10 {
        t.t += 1.0 / 60.0;
        t.scroll(20.0, ScrollPhase::Changed);
        t.frame();
    }
    assert!(
        (t.offset() - 200.0).abs() < 0.5,
        "le contenu suit le doigt : {}",
        t.offset()
    );
    t.scroll(0.0, ScrollPhase::Ended);
    t.run(0.2);
    let mid = t.offset();
    assert!(mid > 250.0, "l'élan continue : {mid}");
    t.run(3.0);
    let end = t.offset();
    assert!(end > mid && end <= 1800.0, "{end}");
    // The momentum ends up stopping.
    t.run(0.5);
    assert_eq!(t.offset(), end);
}

#[test]
fn moves_handled_together_do_not_read_as_a_huge_speed() {
    // The same gesture, each move alone, then two by two at almost the same instant (a busy app).
    let throw = |late: bool| {
        let mut t = T::new(component(|| ScrollView![row_views(500)]));
        t.scroll(0.0, ScrollPhase::Began);
        for i in 0..10 {
            t.t += 1.0 / 120.0;
            if late && i % 2 == 0 {
                // Handled with the next one, 10 µs before it.
                t.t += 1.0 / 120.0 - 1e-5;
                t.scroll(10.0, ScrollPhase::Changed);
                t.t += 1e-5 - 1.0 / 120.0;
            } else {
                t.scroll(10.0, ScrollPhase::Changed);
            }
        }
        t.scroll(0.0, ScrollPhase::Ended);
        t.run(4.0);
        t.offset()
    };
    let (alone, together) = (throw(false), throw(true));
    assert!(alone > 300.0, "{alone}");
    assert!((together - alone).abs() < alone * 0.2, "{together}, {alone}");
}

#[test]
fn fingers_put_down_stop_the_momentum() {
    let mut t = T::new(component(list));
    t.scroll(0.0, ScrollPhase::Began);
    for _ in 0..10 {
        t.t += 1.0 / 60.0;
        t.scroll(30.0, ScrollPhase::Changed);
        t.frame();
    }
    t.scroll(0.0, ScrollPhase::Ended);
    t.run(0.1);
    t.scroll(0.0, ScrollPhase::Began);
    let at = t.offset();
    t.run(0.3);
    assert_eq!(t.offset(), at);
}

#[test]
fn with_a_finger_the_edge_is_elastic() {
    let mut t = T::new(component(list));
    t.scroll(0.0, ScrollPhase::Began);
    for _ in 0..20 {
        t.t += 1.0 / 60.0;
        t.scroll(-30.0, ScrollPhase::Changed);
        t.frame();
    }
    let pulled = t.offset();
    assert!(
        pulled < 0.0 && pulled > -300.0,
        "le contenu dépasse de moins que le doigt : {pulled}"
    );
    t.scroll(0.0, ScrollPhase::Ended);
    t.run(1.0);
    assert_eq!(t.offset(), 0.0, "le ressort le ramène");
}

#[test]
fn without_bounce_the_edge_is_sharp() {
    let mut t = T::new(component(|| {
        ScrollView![row_views(50)].scroll_bounce(ScrollBounce::Never)
    }));
    t.scroll(0.0, ScrollPhase::Began);
    t.t += 1.0 / 60.0;
    t.scroll(-50.0, ScrollPhase::Changed);
    t.frame();
    assert_eq!(t.offset(), 0.0);
    t.scroll(-60.0, ScrollPhase::Wheel);
    t.run(0.3);
    assert_eq!(t.offset(), 0.0);
}

#[test]
fn a_touchpad_without_phases_ends_by_itself() {
    // Windows: only `Changed`s, and the edge comes back when nothing comes any more.
    let mut t = T::new(component(list));
    for _ in 0..10 {
        t.t += 1.0 / 60.0;
        t.scroll(-20.0, ScrollPhase::Changed);
        t.frame();
    }
    assert!(t.offset() < 0.0);
    t.run(1.0);
    assert_eq!(t.offset(), 0.0);
    assert!(!t.s.needs_frame() || t.s.is_animating());
}

#[test]
fn the_content_is_clipped_and_takes_no_clicks_outside_the_view() {
    let clics = Rc::new(Cell::new(0));
    let c = clics.clone();
    let vue = move || {
        let c = c.clone();
        VStack![spacing: 0;
            ScrollView![VStack![spacing: 0;
                Rectangle().frame(280, 150),
                Button("Bas", move || c.set(c.get() + 1)).frame(280, 100),
            ]]
            .frame(300, 100),
            Rectangle().frame(300, 100),
        ]
    };
    let mut t = T::new(component(vue));
    // The button is under the view that scrolls (y 150..250 in the content, the view is 100 high).
    let b = t.s.rects_of("Button")[0];
    assert!(b.y() > 100.0);
    let p = Point::new(b.center().x, b.y() + 10.0);
    t.s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
    t.s.handle(InputEvent::PointerUp {
        position: p,
        button: PointerButton::Primary,
    });
    assert_eq!(clics.get(), 0, "caché, le bouton ne prend pas le clic");
    // The drawing is clipped.
    assert!(t.s.draw_list().to_string().contains("clip Rectangle"));
}

#[test]
fn scroll_to_reaches_the_view() {
    let vue = || {
        ScrollViewReader(|proxy| {
            VStack![spacing: 0;
                Button("Aller", move || proxy.scroll_to(30, Some(UnitPoint::TOP))).frame(300, 40),
                ScrollView![row_views(50)].frame(300, 160),
            ]
        })
    };
    let mut t = T::new(component(vue));
    let b = t.s.rects_of("Button")[0].center();
    t.s.handle(InputEvent::PointerDown {
        position: b,
        button: PointerButton::Primary,
    });
    t.s.handle(InputEvent::PointerUp {
        position: b,
        button: PointerButton::Primary,
    });
    t.frame();
    // Without an animation: at once, the row 30 at the top of the view.
    let sv = t.s.rects_of("ScrollView")[0];
    assert!((t.top(30) - sv.y()).abs() < 0.5, "{} {}", t.top(30), sv.y());
}

#[test]
fn tab_scrolls_to_the_field() {
    let vue = || {
        let a = State::new(String::new());
        let b = State::new(String::new());
        ScrollView![VStack![spacing: 0;
            TextField("Haut", a),
            Rectangle().frame(280, 600),
            TextField("Bas", b),
        ]]
    };
    let mut t = T::new(component(vue));
    for _ in 0..2 {
        t.s.handle(InputEvent::Key {
            key: KeyEquivalent::Tab,
            modifiers: Modifiers::NONE,
            pressed: true,
            repeat: false,
        });
        t.run(0.6);
    }
    let field = t.s.rects_of("TextField")[1];
    assert!(
        field.y() >= 0.0 && field.max_y() <= 200.0,
        "le champ du bas est visible : {field:?}"
    );
}

#[test]
fn page_down_and_end() {
    let mut t = T::new(component(list));
    t.s.handle(InputEvent::Key {
        key: KeyEquivalent::PageDown,
        modifiers: Modifiers::NONE,
        pressed: true,
        repeat: false,
    });
    t.run(0.5);
    assert!((t.offset() - 160.0).abs() < 0.5, "{}", t.offset());
    t.s.handle(InputEvent::Key {
        key: KeyEquivalent::End,
        modifiers: Modifiers::NONE,
        pressed: true,
        repeat: false,
    });
    t.run(0.8);
    assert!((t.offset() - 1800.0).abs() < 0.5, "{}", t.offset());
}

#[test]
fn nested_each_view_keeps_its_axis() {
    let vue = || {
        let rangee = ScrollView![.horizontal; HStack![spacing: 0;
            Rectangle().frame(400, 80), Rectangle().frame(400, 80),
        ]]
        .frame(300, 80);
        ScrollView![VStack![spacing: 0; rangee, row_views(50)]]
    };
    let mut t = T::new(component(vue));
    // A vertical scroll over the horizontal row goes to the vertical view.
    t.scroll(60.0, ScrollPhase::Wheel);
    t.run(0.5);
    let views = t.s.rects_of("ScrollView");
    assert!((views[0].y() - t.s.rects_of("ScrollView")[1].y() - 60.0).abs() < 0.5 || views[1].y() < 0.0);
    // And a horizontal scroll stays with the row.
    t.s.set_now(Instant::from_nanos((t.t * 1e9) as u64));
    t.t += 1.0;
    t.s.handle(InputEvent::Scroll {
        position: Point::new(150.0, 10.0),
        delta: Vector::new(100.0, 0.0),
        phase: ScrollPhase::Wheel,
    });
    t.run(0.5);
    let r = t.s.rects_of("Rectangle")[0];
    assert!(r.x() < -50.0, "la rangée a défilé : {r:?}");
}

#[test]
fn the_offset_is_reported() {
    let vu = Rc::new(Cell::new(0.0f32));
    let v = vu.clone();
    let vue = move || {
        let v = v.clone();
        ScrollView![row_views(50)].on_scroll_offset_change(move |o| v.set(o.y))
    };
    let mut t = T::new(component(vue));
    t.scroll(60.0, ScrollPhase::Wheel);
    t.run(0.5);
    assert!((vu.get() - 60.0).abs() < 0.5, "{}", vu.get());
}

#[test]
fn the_bars_appear_while_scrolling_then_fade() {
    let mut t = T::new(component(list));
    let barres = |t: &T| {
        t.s.draw_list()
            .to_string()
            .lines()
            .filter(|l| l.starts_with("fill Capsule"))
            .count()
    };
    let avant = barres(&t);
    t.scroll(60.0, ScrollPhase::Wheel);
    t.run(0.3);
    assert_eq!(barres(&t), avant + 1, "{}", t.s.draw_list());
    t.run(2.0);
    assert_eq!(barres(&t), avant);
    assert!(!t.s.needs_frame(), "plus rien ne bouge : plus d'image");
}

#[test]
fn dragging_the_bar_scrolls() {
    let mut t = T::new(component(list));
    // The vertical bar is on the right edge; it is held and moved down by 90 points.
    let x = 300.0 - 4.0;
    let p = Point::new(x, 10.0);
    t.s.handle(InputEvent::PointerMoved { position: p });
    t.s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
    t.s.handle(InputEvent::PointerMoved {
        position: Point::new(x, 100.0),
    });
    t.s.handle(InputEvent::PointerUp {
        position: Point::new(x, 100.0),
        button: PointerButton::Primary,
    });
    t.run(0.1);
    assert!(t.offset() > 500.0, "{}", t.offset());
}

#[test]
fn page_down_goes_to_the_list_even_with_a_row_beside_and_a_button_above() {
    // As the `liste` example: a button above, and a row that scrolls sideways at the head of the list.
    let vue = || {
        let rangee = ScrollView![.horizontal; HStack![spacing: 0;
            Rectangle().frame(400, 40), Rectangle().frame(400, 40),
        ]]
        .frame(300, 40);
        VStack![spacing: 0;
            Button("Haut", || {}).frame(300, 20),
            ScrollView![VStack![spacing: 0; rangee, row_views(50)]],
        ]
    };
    let page = |t: &mut T, key| {
        t.s.handle(InputEvent::Key {
            key,
            modifiers: Modifiers::NONE,
            pressed: true,
            repeat: false,
        });
        t.run(0.6);
    };
    let mut t = T::new(component(vue));
    let first = t.top(0);
    // Sans focus.
    page(&mut t, KeyEquivalent::PageDown);
    let after = t.top(0);
    assert!(after < first - 50.0, "la liste a défilé : {first} → {after}");
    // The button above has the focus (Tab): End still scrolls the list.
    page(&mut t, KeyEquivalent::Tab);
    page(&mut t, KeyEquivalent::End);
    assert!(t.top(0) < after - 500.0, "Fin : {}", t.top(0));
    page(&mut t, KeyEquivalent::Home);
    assert!((t.top(0) - first).abs() < 0.5, "Origine : {}", t.top(0));
}
