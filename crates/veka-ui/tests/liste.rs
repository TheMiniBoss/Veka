//! `List` (étape 11, PR Y), sans fenêtre : lignes paresseuses, sélection au clic et au clavier (Maj, ⌘ ou
//! Ctrl), suppression, sections et style `.inset`.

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

/// Les touches tenues (un relâchement qui porte les modificateurs).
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
    // Hauteur minimum d'une ligne : 32.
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
    // Maj + ↓ étend depuis l'ancre (la dernière ligne cliquée).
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
    // ↓ saute le pied et l'en-tête.
    let p = row(&s, 1);
    click(&mut s, p);
    assert_eq!(choix.get(), Some(Key::from("Poire")));
    key(&mut s, KeyEquivalent::ArrowDown, Modifiers::NONE);
    assert_eq!(choix.get(), Some(Key::from("Chou")));
    // Cliquer un en-tête ne choisit rien.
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
    // La ligne prend toute la largeur ; son texte est décalé de la marge du groupe (16) et de la ligne (12).
    let t = s
        .rects_of("Text")
        .into_iter()
        .find(|t| t.y() >= r.y() && t.max_y() <= r.max_y())
        .unwrap();
    assert!((t.x() - r.x() - 28.0).abs() < 0.5, "{t:?} dans {r:?}");
}

#[test]
fn une_liste_vide_ne_plante_pas() {
    // Aucune section (une recherche sans résultat), une section vide, puis des morceaux vides entre d'autres.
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
    // L'hôte envoie les touches tenues avant le clic (Maj et Ctrl n'ont pas d'événement de touche à eux).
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
