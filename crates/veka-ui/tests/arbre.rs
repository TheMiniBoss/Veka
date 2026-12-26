//! `OutlineGroup` (step 14, PR 2): a selection, the open nodes kept by the app, and `reveal`.

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

#[derive(Clone)]
struct Noeud {
    nom: String,
    enfants: Vec<Noeud>,
}

fn n(nom: &str, enfants: Vec<Noeud>) -> Noeud {
    Noeud {
        nom: nom.into(),
        enfants,
    }
}

/// `src` holds `main.vk` and `util`, which holds `fs.vk`; then 40 files, to scroll.
fn arbre() -> Vec<Noeud> {
    let mut v = vec![n(
        "src",
        vec![n("main.vk", vec![]), n("util", vec![n("fs.vk", vec![])])],
    )];
    v.extend((0..40).map(|i| n(&format!("f{i}"), vec![])));
    v.push(n("fin", vec![n("profond.vk", vec![])]));
    v
}

fn group() -> OutlineGroupView<Noeud> {
    OutlineGroup(
        arbre(),
        |n: &Noeud| n.enfants.clone(),
        |n: &Noeud| Text(n.nom.clone()),
    )
    .id(|n: &Noeud| Some(Key::from(n.nom.as_str())))
}

fn surface(view: impl View + 'static) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(300.0, 300.0), 1.0);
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
    s.frame();
}

fn text_rect(s: &Surface, t: &str) -> Option<Rect> {
    let i = s.texts().iter().position(|x| x == t)?;
    Some(s.rects_of("Text")[i])
}

fn hand<T: Clone + 'static>(cell: &Rc<Cell<Option<State<T>>>>, init: T) -> State<T> {
    let s = State::new(init);
    cell.set(Some(s));
    s
}

#[test]
fn un_arbre_avec_selection_se_choisit_comme_une_liste() {
    let cell = Rc::new(Cell::new(None));
    let c = cell.clone();
    let mut s = surface(component(move || group().selection(hand(&c, None::<Key>))));
    let choix = cell.get().unwrap();
    let p = text_rect(&s, "f2").unwrap().center();
    click(&mut s, p);
    assert_eq!(choix.get(), Some(Key::from("f2")));
    assert!(!s.rects_of("ListRow").is_empty());
    // The arrows move through the visible nodes.
    s.handle(InputEvent::Key {
        key: KeyEquivalent::ArrowDown,
        modifiers: Modifiers::NONE,
        pressed: true,
        repeat: false,
    });
    s.frame();
    assert_eq!(choix.get(), Some(Key::from("f3")));
}

#[test]
fn les_noeuds_ouverts_sont_un_etat_de_l_app() {
    let cell = Rc::new(Cell::new(None));
    let c = cell.clone();
    let mut s = surface(component(move || {
        group().expanded_items(hand(&c, HashSet::from([Key::from("src")])))
    }));
    let ouverts = cell.get().unwrap();
    assert!(text_rect(&s, "main.vk").is_some());
    assert!(text_rect(&s, "fs.vk").is_none());
    // The app opens `util`.
    ouverts.update(|o| {
        o.insert(Key::from("util"));
    });
    s.frame();
    assert!(text_rect(&s, "fs.vk").is_some());
    // A click on the chevron of `src` closes it, in the state of the app.
    let chevron = s.rects_of("SystemImage")[0].center();
    click(&mut s, chevron);
    assert_eq!(ouverts.get(), HashSet::from([Key::from("util")]));
    assert!(text_rect(&s, "main.vk").is_none());
}

#[test]
fn reveal_ouvre_les_parents_et_fait_defiler() {
    let cell = Rc::new(Cell::new(None));
    let c = cell.clone();
    let mut s = surface(component(move || {
        group()
            .selection(State::new(None::<Key>))
            .reveal(hand(&c, None::<Key>))
    }));
    let cible = cell.get().unwrap();
    assert!(text_rect(&s, "profond.vk").is_none());
    cible.set(Some(Key::from("profond.vk")));
    for _ in 0..4 {
        s.frame();
    }
    assert_eq!(cible.get(), None, "the request is done");
    let r = text_rect(&s, "profond.vk").expect("its parent is open and the list scrolled to it");
    assert!(r.y() >= 0.0 && r.max_y() <= 300.0, "{r:?}");

    // Inside `src`, two levels down.
    cible.set(Some(Key::from("fs.vk")));
    for _ in 0..4 {
        s.frame();
    }
    let r = text_rect(&s, "fs.vk").expect("src and util are open");
    assert!(r.y() >= 0.0 && r.max_y() <= 300.0, "{r:?}");
}
