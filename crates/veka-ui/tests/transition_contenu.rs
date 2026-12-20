//! `.content_transition(…)` on texts: rolling digits, cross-fade, and at once.

use std::cell::Cell;

use veka_foundation::Instant;
use veka_ui::prelude::*;

thread_local! {
    static COMPTE: Cell<Option<State<i32>>> = const { Cell::new(None) };
    static TRANSITION: Cell<Option<ContentTransition>> = const { Cell::new(None) };
}

fn at(s: &mut Surface, seconds: f64) -> Vec<(f32, f32)> {
    s.frame_at(Instant::from_nanos((seconds * 1e9) as u64))
        .glyphs
        .iter()
        .map(|g| (g.x, g.y))
        .collect()
}

fn compteur() -> impl View {
    let n = State::new(9);
    COMPTE.with(|c| c.set(Some(n)));
    let t = TRANSITION.with(|c| c.get()).unwrap();
    Text(format!("{}", n.get())).content_transition(t)
}

fn surface(t: ContentTransition, reduce_motion: bool) -> Surface {
    TRANSITION.with(|c| c.set(Some(t)));
    let mut s = Surface::new(component(compteur));
    s.set_reduce_motion(reduce_motion);
    s.resize(Size::new(300.0, 100.0), 1.0);
    at(&mut s, 10.0);
    s
}

fn set(n: i32) {
    COMPTE.with(|c| c.get()).unwrap().set(n);
}

#[test]
fn numeric_text_rolls_the_digits_that_change() {
    let mut s = surface(ContentTransition::numeric_text(), false);
    let before = at(&mut s, 10.0);
    assert_eq!(before.len(), 1, "« 9 »");
    set(10);
    at(&mut s, 10.0);
    let mid = at(&mut s, 10.1);
    // The old 9 leaves while the 1 and the 0 arrive.
    assert_eq!(mid.len(), 3, "{mid:?}");
    let end = at(&mut s, 11.0);
    assert_eq!(end.len(), 2, "« 10 »");
    let baseline = end[0].1;
    // Counting up: the old 9 goes up (smaller y), the new digits come from below (larger y).
    assert!(mid[0].1 < baseline, "the 9 rises: {mid:?}");
    assert!(
        mid[1].1 > baseline && mid[2].1 > baseline,
        "the new digits come from below: {mid:?}"
    );
}

#[test]
fn numeric_text_keeps_the_digits_that_stay() {
    let mut s = surface(ContentTransition::numeric_text(), false);
    set(12);
    let first = at(&mut s, 10.0);
    at(&mut s, 11.0);
    let settled = at(&mut s, 11.0);
    assert_eq!(settled.len(), 2, "{first:?}");
    set(13);
    at(&mut s, 12.0);
    let mid = at(&mut s, 12.1);
    // The 1 stays (drawn once, at rest), the 2 leaves and the 3 arrives.
    assert_eq!(mid.len(), 3, "{mid:?}");
    let still = mid.iter().filter(|g| (g.1 - settled[0].1).abs() < 0.01).count();
    assert_eq!(still, 1, "only the 1 stays on its baseline: {mid:?}");
}

#[test]
fn counts_down_and_value_roll_the_other_way() {
    let mut s = surface(ContentTransition::numeric_text_counts_down(true), false);
    set(10);
    at(&mut s, 10.0);
    let mid = at(&mut s, 10.1);
    let end = at(&mut s, 11.0);
    assert!(mid[0].1 > end[0].1, "counting down, the old 9 goes down: {mid:?}");

    let mut s = surface(ContentTransition::numeric_text_value(9.0), false);
    set(10);
    at(&mut s, 10.0);
    let mid = at(&mut s, 10.1);
    let end = at(&mut s, 11.0);
    // The same value: no direction known before, so up.
    assert!(mid[0].1 < end[0].1, "{mid:?}");
}

#[test]
fn reduce_motion_and_opacity_cross_fade_without_moving() {
    for (t, reduce) in [
        (ContentTransition::numeric_text(), true),
        (ContentTransition::OPACITY, false),
    ] {
        let mut s = surface(t, reduce);
        set(10);
        at(&mut s, 10.0);
        let mid = at(&mut s, 10.1);
        let end = at(&mut s, 11.0);
        assert_eq!(mid.len(), 3, "old and new drawn: {mid:?}");
        let baseline = end[0].1;
        assert!(
            mid.iter().all(|g| (g.1 - baseline).abs() < 0.01),
            "nothing moves: {mid:?}"
        );
        assert_eq!(end.len(), 2);
    }
}

#[test]
fn identity_changes_at_once() {
    let mut s = surface(ContentTransition::IDENTITY, false);
    set(10);
    at(&mut s, 10.0);
    assert_eq!(at(&mut s, 10.1).len(), 2);
}
