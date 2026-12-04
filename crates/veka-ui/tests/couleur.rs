//! `ColorPicker`.

use std::cell::Cell;
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn click(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerMoved { position: p });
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

fn selecteur(opacite: bool) -> (Surface, Rc<Cell<Option<State<Color>>>>) {
    let etat: Rc<Cell<Option<State<Color>>>> = Rc::new(Cell::new(None));
    let e = etat.clone();
    let mut s = Surface::new(component(move || {
        let c = State::new(Color::rgba(0.0, 0.0, 1.0, 0.5));
        e.set(Some(c));
        VStack![ColorPicker("Fond", c).supports_opacity(opacite), Spacer()].padding(20)
    }));
    s.resize(Size::new(400.0, 500.0), 1.0);
    s.frame();
    (s, etat)
}

#[test]
fn le_selecteur_s_ouvre_et_change_la_couleur() {
    let (mut s, etat) = selecteur(true);
    let couleur = etat.get().unwrap();
    assert_eq!(s.rects_of("Popover")[0].width(), 0.0, "fermé");
    assert!(s.texts().contains(&"Fond".to_string()));
    // Un clic sur la pastille ouvre la bulle.
    let pastille = s.rects_of("frame")[0];
    click(&mut s, pastille.center());
    assert!(s.rects_of("Popover")[0].width() > 0.0);
    assert!(s.texts().contains(&"#0000FF".to_string()), "{:?}", s.texts());
    // Quatre curseurs : R, V, B et l'opacité.
    assert_eq!(s.rects_of("Slider").iter().filter(|r| r.width() > 0.0).count(), 4);
    // Une couleur toute faite : le rouge garde l'opacité.
    let cases: Vec<_> = s
        .rects_of("RoundedRectangle")
        .into_iter()
        .filter(|r| (r.width() - 24.0).abs() < 0.5)
        .collect();
    assert_eq!(cases.len(), 12);
    click(&mut s, cases[0].center());
    let c = couleur.get();
    assert!(c.r > 0.9 && c.b < 0.3 && (c.a - 0.5).abs() < 0.01, "{c:?}");
    // Un clic au milieu du curseur rouge le met vers 128.
    let rouge = s.rects_of("Slider")[0];
    click(
        &mut s,
        Point::new(rouge.x() + rouge.width() * 0.25, rouge.center().y),
    );
    let c = couleur.get();
    assert!((c.r - 0.25).abs() < 0.1, "{c:?}");
    assert!(c.b < 0.3, "les autres composantes ne bougent pas : {c:?}");
}

#[test]
fn sans_opacite_il_n_y_a_que_trois_curseurs() {
    let (mut s, _) = selecteur(false);
    let pastille = s.rects_of("frame")[0];
    click(&mut s, pastille.center());
    assert_eq!(s.rects_of("Slider").iter().filter(|r| r.width() > 0.0).count(), 3);
}
