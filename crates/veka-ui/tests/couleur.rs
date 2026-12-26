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
    // A number field per channel, and the hexadecimal field.
    assert_eq!(
        s.rects_of("TextField").iter().filter(|r| r.width() > 0.0).count(),
        5
    );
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

fn key(s: &mut Surface, key: KeyEquivalent, modifiers: Modifiers) {
    s.handle(InputEvent::Key {
        key,
        modifiers,
        pressed: true,
        repeat: false,
    });
    s.frame();
}

fn saisir(s: &mut Surface, champ: Rect, texte: &str) {
    click(s, champ.center());
    key(s, KeyEquivalent::Character('a'), Modifiers::COMMAND);
    for c in texte.chars() {
        s.handle(InputEvent::Char(c));
    }
    key(s, KeyEquivalent::Enter, Modifiers::NONE);
}

#[test]
fn on_tape_les_valeurs_en_rgb_en_hsb_et_en_hexadecimal() {
    let (mut s, etat) = selecteur(true);
    let couleur = etat.get().unwrap();
    let pastille = s.rects_of("frame")[0];
    click(&mut s, pastille.center());
    let champs: Vec<Rect> = s
        .rects_of("TextField")
        .into_iter()
        .filter(|r| r.width() > 0.0)
        .collect();
    // Red at 255, typed.
    saisir(&mut s, champs[0], "255");
    let c = couleur.get();
    assert!((c.r - 1.0).abs() < 1e-3 && (c.b - 1.0).abs() < 1e-3, "{c:?}");
    // Hexadecimal, with its alpha.
    saisir(&mut s, champs[4], "#00FF0040");
    let c = couleur.get();
    assert!(
        c.r < 1e-3 && (c.g - 1.0).abs() < 1e-3 && (c.a - 0.25).abs() < 0.01,
        "{c:?}"
    );
    // Without alpha, the opacity stays.
    saisir(&mut s, champs[4], "f00");
    let c = couleur.get();
    assert!(
        (c.r - 1.0).abs() < 1e-3 && c.g < 1e-3 && (c.a - 0.25).abs() < 0.01,
        "{c:?}"
    );
    // In HSB: the hue to 240 gives blue.
    let hsb = s
        .rects_of("Picker")
        .into_iter()
        .find(|r| r.width() > 0.0)
        .expect("the RGB / HSB picker");
    click(&mut s, Point::new(hsb.max_x() - 10.0, hsb.center().y));
    assert!(s.texts().contains(&"H".to_string()), "{:?}", s.texts());
    let champs: Vec<Rect> = s
        .rects_of("TextField")
        .into_iter()
        .filter(|r| r.width() > 0.0)
        .collect();
    saisir(&mut s, champs[0], "240");
    let c = couleur.get();
    assert!(c.r < 1e-3 && (c.b - 1.0).abs() < 1e-3, "{c:?}");
}

#[test]
fn hsb_et_hexadecimal() {
    let (h, sa, b) = to_hsb(Color::rgb(1.0, 0.5, 0.0));
    assert!((h - 30.0).abs() < 0.01 && (sa - 1.0).abs() < 1e-6 && (b - 1.0).abs() < 1e-6);
    let c = from_hsb(h, sa, b, 1.0);
    assert!((c.g - 0.5).abs() < 1e-6);
    assert_eq!(hex_with_alpha(Color::rgba(1.0, 0.0, 0.0, 0.5), true), "#FF000080");
    assert_eq!(parse_hex("#0f0"), Some(Color::rgb(0.0, 1.0, 0.0)));
    assert_eq!(parse_hex("zz"), None);
}

#[test]
fn les_composantes_en_ligne_et_l_alpha_en_deux_moities() {
    let etat: Rc<Cell<Option<State<Color>>>> = Rc::new(Cell::new(None));
    let e = etat.clone();
    let mut s = Surface::new(component(move || {
        let c = State::new(Color::rgba(0.0, 0.0, 1.0, 0.5));
        e.set(Some(c));
        VStack![ColorPicker("Fond", c).inline_components(true), Spacer()].padding(20)
    }));
    s.resize(Size::new(500.0, 400.0), 1.0);
    s.frame();
    let couleur = etat.get().unwrap();
    // R, G, B, A in the row, closed.
    assert_eq!(s.rects_of("Popover")[0].width(), 0.0);
    // (The closed panel's fields are laid out elsewhere, never shown.)
    let row = s.rects_of("Text")[0];
    let fields: Vec<Rect> = s
        .rects_of("TextField")
        .into_iter()
        .filter(|r| (r.width() - 50.0).abs() < 0.5 && (r.center().y - row.center().y).abs() < 10.0)
        .collect();
    assert_eq!(fields.len(), 4, "{fields:?} {:?}", s.rects_of("TextField"));
    // Typing in the G field changes the color.
    saisir(&mut s, fields[1], "255");
    assert!((couleur.get().g - 1.0).abs() < 1e-3, "{:?}", couleur.get());
    // The swatch: the left half opaque, the right half with its alpha.
    let opaque = s.frame().commands.iter().any(|c| {
        matches!(c, veka_graphics::DrawCommand::FillPath { paint, .. }
            if format!("{paint:?}").contains("a: 1.0") && format!("{paint:?}").contains("g: 1.0"))
    });
    assert!(opaque);
}

/// An opaque swatch is one shape: two halves showed a line where they met.
#[test]
fn an_opaque_swatch_is_one_shape() {
    for (alpha, shapes) in [(1.0, 1), (0.5, 2)] {
        let mut s = Surface::new(component(move || {
            let c = State::new(Color::rgba(0.0, 0.25, 0.75, alpha));
            VStack![ColorPicker("Fond", c), Spacer()].padding(20)
        }));
        s.resize(Size::new(500.0, 400.0), 1.0);
        let list = s.frame();
        let drawn = list.commands.iter().filter(|c| {
            matches!(c, veka_graphics::DrawCommand::FillPath { paint, .. }
                if format!("{paint:?}").contains("g: 0.25, b: 0.75"))
        });
        assert_eq!(drawn.count(), shapes, "alpha {alpha}");
    }
}
