//! `List` (step 11, PR Y), without a window: lazy rows, selection by click and keyboard (Shift, ⌘ or Ctrl),
//! deletion, sections and `.inset` style.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(view: impl View + 'static) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(300.0, 400.0), 1.0);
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

/// The keys held down (a release that carries the modifiers).
fn hold(s: &mut Surface, m: Modifiers) {
    s.handle(InputEvent::Key {
        key: KeyEquivalent::Character('x'),
        modifiers: m,
        pressed: false,
        repeat: false,
    });
}

fn key(s: &mut Surface, k: KeyEquivalent, m: Modifiers) {
    s.handle(InputEvent::Key {
        key: k,
        modifiers: m,
        pressed: true,
        repeat: false,
    });
    s.frame();
}

fn row(s: &Surface, i: usize) -> Point {
    s.rects_of("ListRow")[i].center()
}

fn nombres() -> ForEach {
    ForEach(0..10_000, |&i| Text(format!("Ligne {i}")).id(i as i64))
}

#[test]
fn seules_les_lignes_visibles_sont_construites() {
    let s = surface(component(|| List![nombres()]));
    let rows = s.rects_of("ListRow");
    assert!(!rows.is_empty() && rows.len() < 60, "{} lignes", rows.len());
    // Minimum height of a row: 32.
    assert!(rows[0].height() >= 32.0, "{:?}", rows[0]);
    assert!(s.texts().contains(&"Ligne 0".to_string()));
}

#[test]
fn un_clic_choisit_une_ligne_et_les_fleches_bougent() {
    let cell = Rc::new(Cell::new(None));
    let c = cell.clone();
    let mut s = surface(component(move || {
        let choix = State::new(None::<Key>);
        c.set(Some(choix));
        List![selection: choix; nombres()]
    }));
    let choix = cell.get().unwrap();
    let p = row(&s, 3);
    click(&mut s, p);
    assert_eq!(choix.get(), Some(Key::Int(3)));
    key(&mut s, KeyEquivalent::ArrowDown, Modifiers::NONE);
    assert_eq!(choix.get(), Some(Key::Int(4)));
    key(&mut s, KeyEquivalent::ArrowUp, Modifiers::NONE);
    key(&mut s, KeyEquivalent::ArrowUp, Modifiers::NONE);
    assert_eq!(choix.get(), Some(Key::Int(2)));
    key(&mut s, KeyEquivalent::Escape, Modifiers::NONE);
    assert_eq!(choix.get(), None);
}

#[test]
fn maj_etend_et_commande_ajoute() {
    let cell = Rc::new(Cell::new(None));
    let c = cell.clone();
    let mut s = surface(component(move || {
        let choix = State::new(HashSet::<Key>::new());
        c.set(Some(choix));
        List![selection: choix; nombres()]
    }));
    let choix = cell.get().unwrap();
    let p = row(&s, 1);
    click(&mut s, p);
    hold(&mut s, Modifiers::SHIFT);
    let p = row(&s, 4);
    click(&mut s, p);
    let attendu: HashSet<Key> = (1..=4).map(Key::Int).collect();
    assert_eq!(choix.get(), attendu);
    hold(&mut s, Modifiers::COMMAND);
    let p = row(&s, 2);
    click(&mut s, p);
    let p = row(&s, 7);
    click(&mut s, p);
    let attendu: HashSet<Key> = [1, 3, 4, 7].into_iter().map(Key::Int).collect();
    assert_eq!(choix.get(), attendu);
    // Shift + ↓ extends from the anchor (the last row clicked).
    hold(&mut s, Modifiers::NONE);
    let p = row(&s, 5);
    click(&mut s, p);
    key(&mut s, KeyEquivalent::ArrowDown, Modifiers::SHIFT);
    key(&mut s, KeyEquivalent::ArrowDown, Modifiers::SHIFT);
    let attendu: HashSet<Key> = (5..=7).map(Key::Int).collect();
    assert_eq!(choix.get(), attendu);
}

#[test]
fn suppr_efface_les_lignes_choisies() {
    let cell = Rc::new(Cell::new(None));
    let effaces = Rc::new(RefCell::new(Vec::new()));
    let (c, e) = (cell.clone(), effaces.clone());
    let mut s = surface(component(move || {
        let d = State::new((0..20).collect::<Vec<i64>>());
        let choix = State::new(HashSet::<Key>::new());
        c.set(Some((d, choix)));
        let d2 = d;
        let e = e.clone();
        List![selection: choix; ForEach(d.get(), |&i| Text(format!("Ligne {i}")).id(i))].on_delete(
            move |keys| {
                e.borrow_mut().extend(keys.clone());
                d2.update(|v| v.retain(|i| !keys.contains(&Key::Int(*i))));
            },
        )
    }));
    let (donnees, choix) = cell.get().unwrap();
    let p = row(&s, 2);
    click(&mut s, p);
    hold(&mut s, Modifiers::SHIFT);
    let p = row(&s, 3);
    click(&mut s, p);
    key(&mut s, KeyEquivalent::Delete, Modifiers::NONE);
    assert_eq!(effaces.borrow().len(), 2);
    assert_eq!(donnees.get().len(), 18);
    assert!(choix.get().is_empty());
    assert!(!s.texts().contains(&"Ligne 2".to_string()));
    assert!(s.texts().contains(&"Ligne 4".to_string()));
}

#[test]
fn sections_avec_titres_et_pieds() {
    let cell = Rc::new(Cell::new(None));
    let c = cell.clone();
    let mut s = surface(component(move || {
        let choix = State::new(None::<Key>);
        c.set(Some(choix));
        List![selection: choix;
            Section!["Fruits"; ForEach(["Pomme", "Poire"], |&f| Text(f).id(f))].footer("2 fruits"),
            Section!["Légumes"; ForEach(["Chou"], |&f| Text(f).id(f))],
        ]
    }));
    let choix = cell.get().unwrap();
    assert_eq!(s.rects_of("ListHeader").len(), 2);
    assert_eq!(s.rects_of("ListFooter").len(), 1);
    let t = s.texts();
    for m in ["Fruits", "Pomme", "Poire", "2 fruits", "Légumes", "Chou"] {
        assert!(t.contains(&m.to_string()), "{m} dans {t:?}");
    }
    // ↓ skips the footer and the header.
    let p = row(&s, 1);
    click(&mut s, p);
    assert_eq!(choix.get(), Some(Key::from("Poire")));
    key(&mut s, KeyEquivalent::ArrowDown, Modifiers::NONE);
    assert_eq!(choix.get(), Some(Key::from("Chou")));
    // Clicking a header chooses nothing.
    let h = s.rects_of("ListHeader")[0].center();
    click(&mut s, h);
    assert_eq!(choix.get(), Some(Key::from("Chou")));
}

#[test]
fn le_style_inset_met_des_marges() {
    let s = surface(component(|| {
        List![Section!["A"; nombres()]].list_style(ListStyle::Inset)
    }));
    let r = s.rects_of("ListRow")[0];
    // The row takes the whole width; its text is moved by the margin of the group (16) and of the row (12).
    let t = s
        .rects_of("Text")
        .into_iter()
        .find(|t| t.y() >= r.y() && t.max_y() <= r.max_y())
        .unwrap();
    assert!((t.x() - r.x() - 28.0).abs() < 0.5, "{t:?} dans {r:?}");
}

#[test]
fn une_liste_vide_ne_plante_pas() {
    // No section (a search without a result), an empty section, then empty pieces between others.
    let mut s = surface(component(|| List![Vec::<Section>::new()]));
    assert!(s.rects_of("ListRow").is_empty());
    s.frame();
    let mut s = surface(component(|| {
        List![Section!["A"; ForEach(Vec::<i64>::new(), |&i| Text(format!("{i}")))]]
    }));
    assert_eq!(s.rects_of("ListRow").len(), 0);
    key(&mut s, KeyEquivalent::ArrowDown, Modifiers::NONE);
    let s = surface(component(|| {
        List![
            ForEach(Vec::<i64>::new(), |&i| Text(format!("{i}"))),
            ForEach([1i64, 2], |&i| Text(format!("Ligne {i}"))),
            ForEach(Vec::<i64>::new(), |&i| Text(format!("{i}"))),
        ]
    }));
    assert!(s.texts().contains(&"Ligne 1".to_string()) && s.texts().contains(&"Ligne 2".to_string()));
    let s = surface(component(|| {
        ScrollView![LazyVStack![ForEach(Vec::<i64>::new(), |&i| Text(format!("{i}")))]]
    }));
    assert!(s.texts().is_empty());
}

#[test]
fn les_touches_tenues_viennent_avec_le_clic() {
    // The host sends the keys held down before the click (Shift and Ctrl have no key event of their own).
    let cell = Rc::new(Cell::new(None));
    let c = cell.clone();
    let mut s = surface(component(move || {
        let choix = State::new(HashSet::<Key>::new());
        c.set(Some(choix));
        List![selection: choix; nombres()]
    }));
    let choix = cell.get().unwrap();
    let p = row(&s, 1);
    click(&mut s, p);
    s.handle(InputEvent::Modifiers(Modifiers::SHIFT));
    let p = row(&s, 3);
    click(&mut s, p);
    s.handle(InputEvent::Modifiers(Modifiers::COMMAND));
    let p = row(&s, 6);
    click(&mut s, p);
    let attendu: HashSet<Key> = [1, 2, 3, 6].into_iter().map(Key::Int).collect();
    assert_eq!(choix.get(), attendu);
}

fn press(s: &mut Surface, p: Point) {
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerDown { position: p, button });
}

fn release(s: &mut Surface, p: Point) {
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerUp { position: p, button });
    s.frame();
}

fn drag(s: &mut Surface, from: Point, to: Point) {
    press(s, from);
    s.frame();
    for i in 1..=4 {
        let t = i as f32 / 4.0;
        let position = Point::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        s.handle(InputEvent::PointerMoved { position });
        s.frame();
    }
    release(s, to);
}

/// What is in a row takes the click for a gesture, and the row is chosen all the same; a button keeps its click.
#[test]
fn a_row_with_a_gesture_inside_is_still_chosen() {
    let chosen: Rc<Cell<Option<State<Option<Key>>>>> = Rc::default();
    let (taps, pressed, out) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)), chosen.clone());
    let (t, b) = (taps.clone(), pressed.clone());
    let mut s = surface(component(move || {
        let chosen = State::new(None::<Key>);
        out.set(Some(chosen));
        let (t, b) = (t.clone(), b.clone());
        List![selection: chosen;
            Text("Dragged").draggable(Payload::text("x")).id(0),
            Text("Tapped").on_tap(move || t.set(t.get() + 1)).id(1),
            HStack![Text("Shaped"), Spacer()].content_shape(Shape::Rectangle).id(2),
            Button("Button", move || b.set(b.get() + 1)).id(3)]
    }));
    let chosen = chosen.get().unwrap();
    for (i, name) in ["draggable", "onTapGesture", "contentShape"]
        .into_iter()
        .enumerate()
    {
        let p = s.rects_of(name)[0].center();
        click(&mut s, p);
        assert_eq!(chosen.get(), Some(Key::Int(i as i64)), "{name}");
    }
    assert_eq!(taps.get(), 1);
    let p = s.rects_of("Button")[0].center();
    click(&mut s, p);
    assert_eq!((pressed.get(), chosen.get()), (1, Some(Key::Int(2))));
}

#[test]
fn a_gesture_around_a_list_sees_the_clicks_of_its_rows() {
    let taps = Rc::new(Cell::new(0));
    let t = taps.clone();
    let mut s = surface(component(move || {
        let (chosen, t) = (State::new(None::<Key>), t.clone());
        List![selection: chosen; nombres()].on_tap(move || t.set(t.get() + 1))
    }));
    let p = row(&s, 2);
    click(&mut s, p);
    assert_eq!(taps.get(), 1);
}

#[test]
fn a_double_click_or_enter_opens_the_chosen_rows() {
    let opened = Rc::new(RefCell::new(Vec::new()));
    let o = opened.clone();
    let mut s = surface(component(move || {
        let chosen = State::new(HashSet::<Key>::new());
        let o = o.clone();
        List![selection: chosen; nombres()].on_primary_action(move |keys| o.borrow_mut().push(keys))
    }));
    let (a, b) = (row(&s, 1), row(&s, 2));
    click(&mut s, a);
    // Another row: not a double click.
    click(&mut s, b);
    assert!(opened.borrow().is_empty());
    click(&mut s, b);
    assert_eq!(opened.borrow_mut().pop(), Some(vec![Key::Int(2)]));
    // A third click is the first of another pair.
    click(&mut s, b);
    assert!(opened.borrow().is_empty());
    key(&mut s, KeyEquivalent::ArrowDown, Modifiers::SHIFT);
    key(&mut s, KeyEquivalent::Enter, Modifiers::NONE);
    assert_eq!(opened.borrow_mut().pop(), Some(vec![Key::Int(2), Key::Int(3)]));
}

/// The chosen rows move together, and a simple click on one of them leaves it alone chosen.
#[test]
fn rows_are_dragged_to_another_view() {
    let chosen: Rc<Cell<Option<State<HashSet<Key>>>>> = Rc::default();
    let dropped = Rc::new(RefCell::new(Vec::new()));
    let (out, d) = (chosen.clone(), dropped.clone());
    let mut s = surface(component(move || {
        let chosen = State::new(HashSet::<Key>::new());
        out.set(Some(chosen));
        let d = d.clone();
        VStack![
            Rectangle()
                .frame(300.0, 100.0)
                .drop_destination(&["text"], move |items, _| {
                    d.borrow_mut()
                        .extend(items.iter().map(|i| i.as_text().unwrap().to_owned()));
                }),
            List![selection: chosen; nombres()].row_draggable(|keys| Payload::text(&format!("{keys:?}"))),
        ]
    }));
    let chosen = chosen.get().unwrap();
    let to = Point::new(150.0, 50.0);
    let (a, b, c) = (row(&s, 1), row(&s, 2), row(&s, 4));
    click(&mut s, a);
    hold(&mut s, Modifiers::SHIFT);
    click(&mut s, b);
    hold(&mut s, Modifiers::NONE);
    drag(&mut s, b, to);
    assert_eq!(dropped.borrow_mut().pop().as_deref(), Some("[Int(1), Int(2)]"));
    assert_eq!(chosen.get().len(), 2);
    // A row that is not chosen: alone, and chosen by the press.
    drag(&mut s, c, to);
    assert_eq!(dropped.borrow_mut().pop().as_deref(), Some("[Int(4)]"));
    hold(&mut s, Modifiers::SHIFT);
    click(&mut s, b);
    hold(&mut s, Modifiers::NONE);
    assert!(chosen.get().len() > 1);
    click(&mut s, b);
    assert_eq!(chosen.get(), HashSet::from([Key::Int(2)]));
}
