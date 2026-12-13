//! `.alert` and `.confirmation_dialog`: buttons with a role, Enter and Escape.

use std::cell::RefCell;
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

type Log = Rc<RefCell<Vec<&'static str>>>;

fn surface(view: impl View + 'static) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(600.0, 500.0), 1.0);
    s.frame();
    s
}

fn click(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position: p,
        button: PointerButton::Primary,
    });
    for _ in 0..40 {
        s.frame();
    }
}

fn press(s: &mut Surface, key: KeyEquivalent) {
    for pressed in [true, false] {
        s.handle(InputEvent::Key {
            key,
            modifiers: Modifiers::NONE,
            pressed,
            repeat: false,
        });
    }
    for _ in 0..40 {
        s.frame();
    }
}

fn button(s: &Surface, title: &str) -> Point {
    let texts = s.texts();
    let i = texts
        .iter()
        .position(|t| t == title)
        .unwrap_or_else(|| panic!("{title} in {texts:?}"));
    s.rects_of("Text")[i].center()
}

/// A button that opens an alert; `open` is shared to set it from the test.
fn scene(log: Log, open: Rc<RefCell<Option<State<bool>>>>, confirm: bool) -> impl View {
    component(move || {
        let asking = State::new(false);
        *open.borrow_mut() = Some(asking);
        let (l1, l2) = (log.clone(), log.clone());
        let actions = vec![
            AlertAction::cancel("Cancel"),
            AlertAction::destructive("Delete", move || l1.borrow_mut().push("delete")),
            AlertAction::new("Keep", move || l2.borrow_mut().push("keep")),
        ];
        let b = Button("Open", move || asking.set(true));
        if confirm {
            b.confirmation_dialog("Delete?", true, asking, actions, Some("Cannot be undone."))
        } else {
            b.alert("Delete?", asking, actions, Some("Cannot be undone."))
        }
    })
}

#[test]
fn un_bouton_ferme_l_alerte_puis_lance_son_action() {
    let log: Log = Rc::default();
    let open = Rc::default();
    let mut s = surface(scene(log.clone(), open, false));
    // Closed: Enter does nothing.
    press(&mut s, KeyEquivalent::Enter);
    assert!(log.borrow().is_empty());
    let at = button(&s, "Open");
    click(&mut s, at);
    assert!(s.texts().contains(&"Cannot be undone.".to_owned()));
    let at = button(&s, "Delete");
    click(&mut s, at);
    assert_eq!(*log.borrow(), vec!["delete"]);
    assert_eq!(s.rects_of("Sheet")[0].width(), 0.0, "closed");
}

#[test]
fn entree_lance_le_bouton_par_defaut_et_echap_annule() {
    let log: Log = Rc::default();
    let open: Rc<RefCell<Option<State<bool>>>> = Rc::default();
    let mut s = surface(scene(log.clone(), open.clone(), false));
    let state = || open.borrow().unwrap();
    state().set(true);
    s.frame();
    press(&mut s, KeyEquivalent::Enter);
    assert_eq!(*log.borrow(), vec!["keep"], "the first button without a role");
    assert!(!state().get());
    state().set(true);
    s.frame();
    press(&mut s, KeyEquivalent::Escape);
    assert_eq!(*log.borrow(), vec!["keep"]);
    assert!(!state().get());
}

#[test]
fn le_dialogue_de_confirmation_met_annuler_en_dernier() {
    let log: Log = Rc::default();
    let open: Rc<RefCell<Option<State<bool>>>> = Rc::default();
    let mut s = surface(scene(log, open.clone(), true));
    open.borrow().unwrap().set(true);
    s.frame();
    let (d, k, c) = (button(&s, "Delete"), button(&s, "Keep"), button(&s, "Cancel"));
    assert!(d.y < k.y && k.y < c.y, "{d:?} {k:?} {c:?}");
    assert!((d.x - c.x).abs() < 1.0);
}

#[test]
fn une_alerte_sans_bouton_a_un_ok() {
    let s = surface(component(|| {
        let shown = State::new(true);
        Text("Behind").alert("Saved", shown, vec![], None)
    }));
    assert!(s.texts().contains(&"OK".to_owned()));
    assert!(s.texts().contains(&"Saved".to_owned()));
}
