//! Tips (TipKit): rules, invalidation, what is kept, and the popover.

use std::cell::RefCell;
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton, UserDefaults, set_local_now, set_standard_defaults};

fn fresh() {
    set_standard_defaults(UserDefaults::in_memory());
    Tips::reset_datastore();
    Tips::set_frequency(TipFrequency::Immediate);
}

fn surface(view: impl View + 'static) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(400.0, 400.0), 1.0);
    settle(&mut s);
    s
}

fn settle(s: &mut Surface) {
    for _ in 0..4 {
        s.frame();
    }
}

fn click(s: &mut Surface, p: Point) {
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerDown { position: p, button });
    s.handle(InputEvent::PointerUp { position: p, button });
    settle(s);
}

fn shows(s: &Surface, text: &str) -> bool {
    s.texts().iter().any(|t| t == text)
}

#[test]
fn a_tip_waits_for_its_event_and_stays_closed_once_closed() {
    fresh();
    let tip = Tip::new("star", "Favorites")
        .message("Keep it at hand")
        .after_event("opened", 2);
    let mut s = surface(TipView(tip.clone()));
    assert!(!shows(&s, "Favorites"));
    assert_eq!(tip.status(), TipStatus::Pending);
    Tips::donate("opened");
    settle(&mut s);
    assert!(!shows(&s, "Favorites"));
    Tips::donate("opened");
    settle(&mut s);
    assert!(
        shows(&s, "Favorites") && shows(&s, "Keep it at hand"),
        "{:?}",
        s.texts()
    );
    let close = *s.rects_of("Button").last().unwrap();
    click(&mut s, close.center());
    assert!(!shows(&s, "Favorites"));
    assert_eq!(
        tip.status(),
        TipStatus::Invalidated(TipInvalidationReason::Closed)
    );
    let s = surface(TipView(tip));
    assert!(!shows(&s, "Favorites"));
}

#[test]
fn its_buttons_call_the_action_and_invalidating_hides_it() {
    fresh();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = seen.clone();
    let tip = Tip::new("actions", "Title")
        .action("learn", "Learn more")
        .on_action(move |id| log.borrow_mut().push(id.to_owned()));
    let mut s = surface(TipView(tip.clone()));
    let first = s.rects_of("Button")[0];
    click(&mut s, first.center());
    assert_eq!(*seen.borrow(), ["learn"]);
    assert!(shows(&s, "Title"));
    tip.invalidate(TipInvalidationReason::ActionPerformed);
    settle(&mut s);
    assert!(!shows(&s, "Title"));
}

#[test]
fn a_daily_frequency_lets_one_new_tip_through_a_day() {
    fresh();
    let at = |day: i64| {
        set_local_now(Some(Rc::new(move || {
            veka_ui::DateTime::from_seconds_since_epoch(day * 86_400 + 100)
        })));
    };
    at(10);
    Tips::set_frequency(TipFrequency::Daily);
    let a = Tip::new("a", "First tip");
    let b = Tip::new("b", "Second tip");
    let s = surface(VStack![TipView(a.clone()), TipView(b.clone())]);
    assert!(
        shows(&s, "First tip") && !shows(&s, "Second tip"),
        "{:?}",
        s.texts()
    );
    assert_eq!(b.status(), TipStatus::Pending);
    at(11);
    assert_eq!(b.status(), TipStatus::Available);
    // The one already seen stays.
    assert_eq!(a.status(), TipStatus::Available);
    set_local_now(None);
}

#[test]
fn the_history_is_kept_and_the_testing_switches_work() {
    fresh();
    let tip = Tip::new("kept", "Kept").max_display_count(1);
    let s = surface(TipView(tip.clone()));
    assert!(shows(&s, "Kept"));
    // Still shown in this launch, though counted once.
    assert_eq!(tip.status(), TipStatus::Available);
    assert_eq!(
        UserDefaults::standard().get::<i64>("veka.tips.tip.kept.shown"),
        Some(1)
    );
    tip.invalidate(TipInvalidationReason::Closed);
    Tips::show_all_tips_for_testing();
    assert_eq!(tip.status(), TipStatus::Available);
    Tips::hide_all_tips_for_testing();
    assert_eq!(tip.status(), TipStatus::Pending);
    Tips::reset_datastore();
    assert_eq!(tip.status(), TipStatus::Available);
    assert_eq!(
        UserDefaults::standard().get::<i64>("veka.tips.tip.kept.shown"),
        None
    );
}

#[test]
fn a_rule_on_a_value_follows_the_state() {
    fresh();
    let logged = Rc::new(std::cell::Cell::new(None::<State<bool>>));
    let keep = logged.clone();
    let mut s = surface(component(move || {
        let on = State::new(false);
        keep.set(Some(on));
        TipView(Tip::new("account", "Sync").rule(on.get()))
    }));
    assert!(!shows(&s, "Sync"));
    logged.get().unwrap().set(true);
    settle(&mut s);
    assert!(shows(&s, "Sync"));
}

#[test]
fn a_popover_tip_opens_on_its_view_and_a_click_beside_closes_it() {
    fresh();
    let tip = Tip::new("share", "Share it");
    let mut s = surface(Button("Share", || {}).popover_tip(tip.clone()));
    assert!(shows(&s, "Share it"), "{:?}", s.texts());
    click(&mut s, Point::new(5.0, 395.0));
    assert!(!shows(&s, "Share it"), "{:?}", s.texts());
    assert_eq!(
        tip.status(),
        TipStatus::Invalidated(TipInvalidationReason::Closed)
    );
}

/// Seen on a real Mac: the popover was wider than the tip, its close button floating before the edge.
#[test]
fn the_close_button_of_a_popover_tip_is_at_its_edge() {
    for (id, message) in [
        ("short", "Short."),
        (
            "long",
            "A much longer message that has to wrap on several lines because it does not fit.",
        ),
    ] {
        let mut s = Surface::new(
            Button("Go", || {})
                .popover_tip(Tip::new(id, "Share it").message(message))
                .control_style(ControlStyle::Classic),
        );
        s.resize(Size::new(600.0, 400.0), 1.0);
        for _ in 0..30 {
            s.frame();
        }
        let popover = s.rects_of("Popover")[0];
        let close = s.rects_of("Button")[1];
        assert!(
            (popover.max_x() - close.max_x() - 24.0).abs() < 1.0,
            "{id}: {popover:?} {close:?}"
        );
        assert!(popover.width() <= 304.5, "{popover:?}");
    }
}

/// Seen on a real Mac: in Veka's look the tip took the place of the view it is about.
#[test]
fn a_popover_tip_does_not_cover_its_view() {
    fresh();
    let mut s = surface(Button("Share", || {}).popover_tip(Tip::new("beside", "Share it")));
    for _ in 0..60 {
        s.frame();
    }
    let (view, popover) = (s.rects_of("Button")[0], s.rects_of("Popover")[0]);
    assert!(
        popover.y() >= view.max_y() || popover.max_y() <= view.y(),
        "{view:?} {popover:?}"
    );
    assert!(shows(&s, "Share") && shows(&s, "Share it"));
}
