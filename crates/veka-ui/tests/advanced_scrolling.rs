//! Advanced scrolling, without a window: pages and views to stop on, the id at the start shared with a
//! state, effects that follow the scroll, sizes taken from the scroll view, visibility, margins.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use veka_foundation::Instant;
use veka_graphics::DrawCommand;
use veka_ui::InputEvent;
use veka_ui::prelude::*;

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

    /// A trackpad gesture of `steps` moves of `dy`, one per frame, then let go.
    fn swipe(&mut self, dy: f32, steps: usize) {
        self.scroll(0.0, ScrollPhase::Began);
        for _ in 0..steps {
            self.t += 1.0 / 60.0;
            self.scroll(dy, ScrollPhase::Changed);
            self.frame();
        }
        self.scroll(0.0, ScrollPhase::Ended);
    }

    /// How far the content went up.
    fn offset(&self) -> f32 {
        self.s.rects_of("ScrollView")[0].y() - self.s.rects_of("VStack")[0].y()
    }
}

/// `n` rows of `h` points, with their index as id, in a stack of targets.
fn rows(n: i64, h: f32) -> Element {
    let rows = (0..n)
        .map(|i| Text(format!("Row {i}")).frame(280, h).id(i))
        .collect();
    veka_ui::views::stack(Axis::Vertical, Some(0.0), rows).scroll_target_layout()
}

#[test]
fn a_page_at_a_time() {
    let mut t = T::new(component(|| {
        ScrollView![rows(50, 40.0)].scroll_target_behavior(ScrollTargetBehavior::Paging)
    }));
    // A quick swipe: one page, not more.
    t.swipe(30.0, 4);
    t.run(2.0);
    assert!((t.offset() - 200.0).abs() < 0.5, "{}", t.offset());
    // A short slow move: back to the page.
    t.swipe(2.0, 10);
    t.run(2.0);
    assert!((t.offset() - 200.0).abs() < 0.5, "{}", t.offset());
    // A turn of the wheel: the next page.
    t.scroll(40.0, ScrollPhase::Wheel);
    t.run(1.0);
    assert!((t.offset() - 400.0).abs() < 0.5, "{}", t.offset());
    // Back up.
    t.swipe(-30.0, 4);
    t.run(2.0);
    assert!((t.offset() - 200.0).abs() < 0.5, "{}", t.offset());
}

#[test]
fn view_aligned_stops_on_the_edge_of_a_row() {
    let mut t = T::new(component(|| {
        ScrollView![rows(50, 70.0)].scroll_target_behavior(ScrollTargetBehavior::ViewAligned)
    }));
    t.swipe(25.0, 6);
    t.run(3.0);
    let o = t.offset();
    assert!(o > 100.0, "{o}");
    assert!((o / 70.0 - (o / 70.0).round()).abs() < 0.01, "on a row: {o}");
    // The wheel too.
    t.scroll(30.0, ScrollPhase::Wheel);
    t.run(1.0);
    let o2 = t.offset();
    assert!(
        o2 > o && (o2 / 70.0 - (o2 / 70.0).round()).abs() < 0.01,
        "{o} {o2}"
    );
}

#[test]
fn the_scroll_position_and_its_state_follow_each_other() {
    let cell: Rc<Cell<Option<State<Option<i64>>>>> = Rc::new(Cell::new(None));
    let c = cell.clone();
    let mut t = T::new(component(move || {
        let id = State::new(None::<i64>);
        c.set(Some(id));
        ScrollView![rows(50, 40.0)].scroll_position(id)
    }));
    let id = cell.get().unwrap();
    // The state scrolls.
    id.set(Some(10));
    t.run(1.0);
    assert!((t.offset() - 400.0).abs() < 0.5, "{}", t.offset());
    assert_eq!(id.get(), Some(10));
    // Scrolling changes the state: the first row at least half in view.
    t.scroll(-180.0, ScrollPhase::Wheel);
    t.run(1.0);
    assert!((t.offset() - 220.0).abs() < 0.5, "{}", t.offset());
    assert_eq!(id.get(), Some(5));
}

fn layers(s: &Surface) -> Vec<f32> {
    s.draw_list()
        .commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::PushLayer { opacity } => Some(*opacity),
            _ => None,
        })
        .collect()
}

#[test]
fn a_scroll_transition_follows_the_edge() {
    let mut t = T::new(component(|| {
        let rows = (0..20)
            .map(|i| {
                Text(format!("Row {i}"))
                    .frame(280, 40)
                    .scroll_transition(|e, phase| e.opacity(1.0 - phase.value.abs()))
            })
            .collect();
        ScrollView![veka_ui::views::stack(Axis::Vertical, Some(0.0), rows)]
    }));
    // Five rows in view, the others below are faded out entirely.
    assert!(layers(&t.s).iter().all(|&o| o == 0.0));
    // Half of the first row above the edge, half of the sixth below.
    t.scroll(20.0, ScrollPhase::Wheel);
    t.run(1.0);
    let mut l = layers(&t.s);
    l.sort_by(f32::total_cmp);
    assert!(
        l.iter().filter(|&&o| (o - 0.5).abs() < 0.01).count() == 2,
        "{l:?}"
    );
    assert_eq!(
        scroll_transition_phase(
            Rect::new(0.0, -20.0, 10.0, 40.0),
            Rect::new(0.0, 0.0, 10.0, 200.0),
            Axis::Vertical
        ),
        ScrollTransitionPhase { value: -0.5 }
    );
}

#[test]
fn a_visual_effect_reads_its_frame_in_the_scroll_view() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s2 = seen.clone();
    let mut t = T::new(component(move || {
        let s3 = s2.clone();
        ScrollView![VStack![
            spacing: 0;
            Rectangle().frame(280, 100),
            Rectangle().frame(280, 40).visual_effect(move |e, proxy| {
                let y = proxy.frame(CoordinateSpace::ScrollView).y();
                s3.borrow_mut().push(y);
                e.offset(0.0, -y * 0.5)
            }),
            Rectangle().frame(280, 600),
        ]]
    }));
    assert_eq!(seen.borrow().last().copied(), Some(100.0));
    t.scroll(60.0, ScrollPhase::Wheel);
    t.run(1.0);
    assert_eq!(seen.borrow().last().copied(), Some(40.0));
    let moved =
        t.s.draw_list()
            .commands
            .iter()
            .any(|c| matches!(c, DrawCommand::PushTransform(m) if (m.ty + 20.0).abs() < 0.01));
    assert!(moved);
}

#[test]
fn a_size_taken_from_the_scroll_view() {
    let t = T::new(component(|| {
        let cards = (0..6)
            .map(|_| Rectangle().container_relative_frame(ScrollAxes::HORIZONTAL, 3, 1, 6.0))
            .collect();
        ScrollView![.horizontal; veka_ui::views::stack(Axis::Horizontal, Some(6.0), cards)].frame(300, 100)
    }));
    let r = t.s.rects_of("containerRelativeFrame")[0];
    assert_eq!(r.width(), 96.0);
    assert_eq!(r.height(), 100.0);
}

#[test]
fn visibility_in_the_scroll_view() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s2 = seen.clone();
    let mut t = T::new(component(move || {
        let s3 = s2.clone();
        ScrollView![VStack![
            spacing: 0;
            Rectangle().frame(280, 300),
            Rectangle()
                .frame(280, 40)
                .on_scroll_visibility_change(0.5, move |v| s3.borrow_mut().push(v)),
            Rectangle().frame(280, 600),
        ]]
    }));
    assert!(seen.borrow().is_empty(), "not in view at first: no call");
    t.scroll(130.0, ScrollPhase::Wheel);
    t.run(1.0);
    assert_eq!(*seen.borrow(), [true]);
    t.scroll(-100.0, ScrollPhase::Wheel);
    t.run(1.0);
    assert_eq!(*seen.borrow(), [true, false]);
}

#[test]
fn content_margins_and_no_clip() {
    let mut t = T::new(component(|| {
        ScrollView![rows(50, 40.0)]
            .content_margins(Insets {
                top: 20.0,
                leading: 0.0,
                bottom: 30.0,
                trailing: 0.0,
            })
            .scroll_clip_disabled()
    }));
    let sv = t.s.rects_of("ScrollView")[0];
    assert_eq!(t.s.rects_of("VStack")[0].y(), sv.y() + 20.0);
    for _ in 0..40 {
        t.scroll(200.0, ScrollPhase::Wheel);
        t.run(0.02);
    }
    t.run(2.0);
    // 2000 of rows and 50 of margins in 200.
    assert!((t.offset() + 20.0 - 1850.0).abs() < 0.5, "{}", t.offset());
    let clipped =
        t.s.draw_list()
            .commands
            .iter()
            .any(|c| matches!(c, DrawCommand::PushClip { rect, .. } if *rect == sv));
    assert!(!clipped);
}
