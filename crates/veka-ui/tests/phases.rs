//! `phase_animator`: phases played once per trigger, or in a loop.

use std::cell::Cell;

use veka_foundation::Instant;
use veka_ui::prelude::*;

thread_local! {
    static ENVOIS: Cell<Option<State<u32>>> = const { Cell::new(None) };
}

fn at(s: &mut Surface, seconds: f64) -> f32 {
    s.frame_at(Instant::from_nanos((seconds * 1e9) as u64));
    s.rects_of("Rectangle")[0].width()
}

fn declenchee() -> impl View {
    let envois = State::new(0u32);
    ENVOIS.with(|c| c.set(Some(envois)));
    Rectangle().phase_animator(
        vec![100.0f32, 200.0, 100.0],
        Some(envois.get()),
        |v, &w| v.frame(w, 40),
        |_| Animation::linear(0.2),
    )
}

fn surface(view: Element) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(400.0, 300.0), 1.0);
    s
}

#[test]
fn a_trigger_plays_the_phases_once() {
    let mut s = surface(component(declenchee));
    assert_eq!(at(&mut s, 10.0), 100.0);
    assert_eq!(at(&mut s, 11.0), 100.0, "nothing before the trigger");
    ENVOIS.with(|c| c.get()).unwrap().set(1);
    let mut widths = Vec::new();
    let mut t = 11.0;
    while t < 13.0 {
        widths.push(at(&mut s, t));
        t += 1.0 / 60.0;
    }
    let max = widths.iter().copied().fold(0.0, f32::max);
    assert!(max > 190.0, "it reaches the second phase: {widths:?}");
    assert_eq!(
        *widths.last().unwrap(),
        100.0,
        "and comes back to the first: {widths:?}"
    );
    // Then it stops.
    assert_eq!(at(&mut s, 14.0), 100.0);
    assert!(!s.needs_frame(), "no more frames once the phases are played");
}

#[test]
fn without_trigger_the_phases_loop() {
    let mut s = surface(component(|| {
        Rectangle().phase_animator(
            vec![100.0f32, 200.0],
            None::<u32>,
            |v, &w| v.frame(w, 40),
            |_| Animation::linear(0.2),
        )
    }));
    let mut widths = Vec::new();
    let mut t = 10.0;
    while t < 12.0 {
        widths.push(at(&mut s, t));
        t += 1.0 / 60.0;
    }
    let highs = widths
        .windows(2)
        .filter(|w| w[0] < 195.0 && w[1] >= 195.0)
        .count();
    assert!(highs >= 3, "several cycles in two seconds: {widths:?}");
}
