//! Where the focus starts, groups with their own default, the arrow keys between views, and announcements.

use accesskit::Live;
use veka_foundation::{Instant, Key as K, Modifiers};
use veka_ui::InputEvent;
use veka_ui::access::accesskit;
use veka_ui::prelude::*;

fn surface(view: Element) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    s.frame();
    s
}

fn key(s: &mut Surface, key: K, modifiers: Modifiers) {
    s.handle(InputEvent::Key {
        key,
        modifiers,
        pressed: true,
        repeat: false,
    });
    s.frame();
}

fn cell() -> Element {
    Rectangle().focusable().frame(40, 40)
}

/// The corner of the view with the focus.
fn at(s: &Surface) -> Option<(f32, f32)> {
    s.focused_rect().map(|r| (r.x(), r.y()))
}

#[test]
fn the_focus_starts_where_the_view_says() {
    let mut s = surface(
        component(|| {
            let focus = State::new(None::<&'static str>);
            VStack![
                Text(format!("{:?}", focus.get())),
                cell().focused_equals(focus, "first"),
                cell().focused_equals(focus, "second"),
            ]
            .default_focus(focus, "second")
        })
        .into_element(),
    );
    assert_eq!(s.texts(), ["Some(\"second\")"]);
    // Only once: the person who leaves it is not brought back.
    key(&mut s, K::Tab, Modifiers::SHIFT);
    assert_eq!(s.texts(), ["Some(\"first\")"]);
    s.frame();
    assert_eq!(s.texts(), ["Some(\"first\")"]);
}

#[test]
fn a_sheet_starts_on_its_default_view_each_time() {
    thread_local!(static OPEN: std::cell::Cell<Option<State<bool>>> = const { std::cell::Cell::new(None) });
    let mut s = surface(
        component(|| {
            let open = State::new(false);
            OPEN.set(Some(open));
            cell().sheet(
                open,
                HStack![cell(), cell().frame(60, 60).prefers_default_focus(true)],
            )
        })
        .into_element(),
    );
    let open = OPEN.get().unwrap();
    assert_eq!(at(&s), None, "the sheet is closed");
    let mut seen = Vec::new();
    for i in 0..2 {
        open.set(true);
        for k in 0..40 {
            s.frame_at(Instant::from_nanos((f64::from(i * 100 + k) * 5e7) as u64));
        }
        seen.push(at(&s).expect("a view of the sheet has the focus"));
        key(&mut s, K::Tab, Modifiers::NONE);
        assert_ne!(at(&s), Some(seen[0]), "the other one");
        open.set(false);
        for k in 40..90 {
            s.frame_at(Instant::from_nanos((f64::from(i * 100 + k) * 5e7) as u64));
        }
        assert_eq!(at(&s), None);
    }
    assert_eq!(seen[0], seen[1]);
}

#[test]
fn tab_enters_a_scope_by_its_default_view() {
    let row = |n: usize, prefers: usize| {
        let cells = (0..n).map(|i| cell().prefers_default_focus(i == prefers));
        stack(Axis::Horizontal, 8.0, cells.collect())
    };
    let mut s = surface(VStack![spacing: 0; cell(), row(3, 1).focus_scope()]);
    // The first default of the window.
    let inside = at(&s).unwrap();
    key(&mut s, K::Tab, Modifiers::NONE);
    let last = at(&s).unwrap();
    assert!(last.0 > inside.0, "Tab goes on inside the scope");
    key(&mut s, K::Tab, Modifiers::NONE);
    assert!(at(&s).unwrap().1 < inside.1, "then out of it");
    key(&mut s, K::Tab, Modifiers::NONE);
    assert_eq!(at(&s), Some(inside));
}

#[test]
fn the_arrows_move_in_a_section_then_to_the_next() {
    let row = || HStack![spacing: 10; cell(), cell(), cell()];
    let mut s = surface(VStack![spacing: 20;
        VStack![spacing: 10; row(), row()].focus_section(),
        row().focus_section(),
        cell(),
    ]);
    key(&mut s, K::Tab, Modifiers::NONE);
    let (x, y) = at(&s).unwrap();
    for (k, to) in [
        (K::ArrowRight, (x + 50.0, y)),
        (K::ArrowDown, (x + 50.0, y + 50.0)),
        (K::ArrowDown, (x + 50.0, y + 110.0)),
        // Outside any section: the arrows do not go there.
        (K::ArrowDown, (x + 50.0, y + 110.0)),
        (K::ArrowLeft, (x, y + 110.0)),
        (K::ArrowLeft, (x, y + 110.0)),
        (K::ArrowUp, (x, y + 50.0)),
    ] {
        key(&mut s, k, Modifiers::NONE);
        assert_eq!(at(&s), Some(to), "{k:?}");
    }
}

fn said(s: &Surface) -> Vec<(u64, String, Live)> {
    s.accessibility_update()
        .nodes
        .iter()
        .filter_map(|(id, n)| Some((id.0, n.label()?.to_owned(), n.live()?)))
        .collect()
}

#[test]
fn announcements_are_new_live_elements() {
    let mut s = surface(Text("Hello").into_element());
    assert!(said(&s).is_empty() && !s.needs_frame_now());
    announce("Saved");
    assert!(s.needs_frame_now());
    s.frame_at(Instant::from_nanos(1_000_000_000));
    let first = said(&s);
    assert_eq!(first.len(), 1);
    assert_eq!((first[0].1.as_str(), first[0].2), ("Saved", Live::Polite));
    // The same words again: another element, so that they are said again.
    announce_with("Saved", AnnouncementPriority::High);
    s.frame_at(Instant::from_nanos(2_000_000_000));
    let second = said(&s);
    assert_eq!((second.len(), second[0].2), (1, Live::Assertive));
    assert_ne!(first[0].0, second[0].0);
    s.frame_at(Instant::from_nanos(9_000_000_000));
    assert!(
        said(&s).is_empty(),
        "not left for the one who explores the window"
    );
}
