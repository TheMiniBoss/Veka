use std::cell::Cell;
use std::rc::Rc;

use veka_ui::prelude::*;

#[test]
fn state_is_kept_and_views_are_nested() {
    fn row() -> impl View {
        let mut n = State::new(10);
        Button(format!("ligne {n}"), move || n += 5)
    }
    fn parent() -> impl View {
        let mut n = State::new(0);
        VStack![Button(format!("parent {n}"), move || n += 1), component(row)]
    }
    let mut s = Surface::new(component(parent));
    s.resize(Size::new(300.0, 300.0), 1.0);
    s.frame();
    let b = s.rects_of("Button");
    let (p, l) = (b[0].center(), b[1].center());
    let tap = |s: &mut Surface, at: Point| {
        s.handle(veka_ui::InputEvent::PointerDown {
            position: at,
            button: veka_ui::PointerButton::Primary,
        });
        s.handle(veka_ui::InputEvent::PointerUp {
            position: at,
            button: veka_ui::PointerButton::Primary,
        });
        s.frame();
    };
    tap(&mut s, l);
    assert_eq!(s.texts(), vec!["parent 0", "ligne 15"]);
    // Evaluating the parent again keeps the state of the child view.
    tap(&mut s, p);
    assert_eq!(s.texts(), vec!["parent 1", "ligne 15"]);
}

#[test]
fn the_waker_is_called_outside_an_event() {
    thread_local!(static ETAT: Cell<Option<State<i32>>> = const { Cell::new(None) });
    fn sample_view() -> impl View {
        let n = State::new(1);
        ETAT.with(|e| e.set(Some(n)));
        Text(format!("{n}"))
    }
    let mut s = Surface::new(component(sample_view));
    s.resize(Size::new(100.0, 100.0), 1.0);
    s.frame();
    let woken = Rc::new(Cell::new(0));
    let w = woken.clone();
    s.set_waker(move || w.set(w.get() + 1));
    let n = ETAT.with(|e| e.get()).unwrap();
    n.set(2);
    n.set(3);
    assert_eq!(woken.get(), 1, "un seul réveil pour plusieurs changements");
    assert!(s.needs_frame());
    s.frame();
    assert_eq!(s.texts(), vec!["3"]);
}

#[test]
fn states_go_away_with_the_surface() {
    thread_local!(static ETAT: Cell<Option<State<i32>>> = const { Cell::new(None) });
    fn sample_view() -> impl View {
        let n = State::new(1);
        ETAT.with(|e| e.set(Some(n)));
        Text("x")
    }
    let s = Surface::new(component(sample_view));
    let n = ETAT.with(|e| e.get()).unwrap();
    assert!(n.is_alive());
    drop(s);
    assert!(!n.is_alive());
}

#[test]
#[should_panic(expected = "while a view is evaluated")]
fn state_outside_a_view() {
    let _ = State::new(0);
}

#[test]
#[should_panic(expected = "same order")]
fn the_order_of_the_states_is_checked() {
    thread_local!(static FLAG: Cell<bool> = const { Cell::new(false) });
    fn sample_view() -> impl View {
        if FLAG.with(|f| f.get()) {
            let _texte = State::new(String::new());
        }
        let mut n = State::new(0);
        Button(format!("{n}"), move || {
            FLAG.with(|f| f.set(true));
            n += 1;
        })
    }
    let mut s = Surface::new(component(sample_view));
    s.resize(Size::new(100.0, 100.0), 1.0);
    s.frame();
    let at = s.rects_of("Button")[0].center();
    s.handle(veka_ui::InputEvent::PointerDown {
        position: at,
        button: veka_ui::PointerButton::Primary,
    });
    s.handle(veka_ui::InputEvent::PointerUp {
        position: at,
        button: veka_ui::PointerButton::Primary,
    });
    s.frame();
}

/// The view of a plugin that stops early on an error, or that skips a state: nothing stops, and a state
/// never becomes the one of another type.
#[test]
fn a_plugin_view_may_change_its_number_of_states() {
    thread_local! {
        static STEP: Cell<u32> = const { Cell::new(0) };
        static COUNT: Cell<Option<State<i64>>> = const { Cell::new(None) };
    }
    fn view() -> impl View {
        veka_ui::match_states_by_type();
        let size = State::new(1.5_f64);
        let step = STEP.get();
        if step == 1 {
            return Text(format!("error {size}"));
        }
        let name = (step != 2).then(|| State::new("name".to_string()));
        let count = State::new(7_i64);
        COUNT.set(Some(count));
        Text(format!("{size} {} {count}", name.map_or("-".into(), |n| n.get())))
    }
    let mut s = Surface::new(component(view));
    s.resize(Size::new(300.0, 100.0), 1.0);
    s.frame();
    assert_eq!(s.texts(), vec!["1.5 name 7"]);
    let count = COUNT.get().unwrap();
    for (step, value, shown) in [
        (1, 8, "error 1.5"),
        (0, 9, "1.5 name 9"),
        (2, 10, "1.5 - 10"),
        (0, 11, "1.5 name 11"),
    ] {
        STEP.set(step);
        count.set(value);
        s.frame();
        assert_eq!(s.texts(), vec![shown]);
    }
}
