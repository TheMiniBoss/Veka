//! `.sheet` and `.popover`.

use std::cell::Cell;
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

type Etat = Rc<Cell<Option<State<bool>>>>;

fn surface(view: impl View + 'static) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    s
}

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

fn escape(s: &mut Surface) {
    s.handle(InputEvent::Key {
        key: KeyEquivalent::Escape,
        modifiers: Modifiers::NONE,
        pressed: true,
        repeat: false,
    });
    s.frame();
}

fn with(kind: &'static str) -> (Surface, Etat, Rc<Cell<u32>>) {
    let etat: Etat = Rc::new(Cell::new(None));
    let (e, clics) = (etat.clone(), Rc::new(Cell::new(0)));
    let c = clics.clone();
    let s = surface(component(move || {
        let ouvert = State::new(false);
        e.set(Some(ouvert));
        let c = c.clone();
        let contenu = VStack![
            Button("Dans la feuille", move || c.set(c.get() + 1)),
            Text("Bonjour")
        ]
        .padding(10);
        let base = VStack![
            Button("Ouvrir", move || ouvert.set(true)),
            Button("Dessous", || {}),
            Spacer()
        ];
        match kind {
            "sheet" => base.sheet(ouvert, contenu),
            _ => base.popover(ouvert, contenu),
        }
    }));
    (s, etat, clics)
}

fn center_of_the_text(s: &Surface, nom: &str) -> Point {
    let i = s.texts().iter().position(|t| t == nom).unwrap();
    s.rects_of("Text")[i].center()
}

#[test]
fn the_sheet_opens_in_the_center_and_closes_with_escape() {
    let (mut s, etat, clics) = with("sheet");
    let ouvert = etat.get().unwrap();
    assert_eq!(s.rects_of("Sheet")[0].width(), 0.0, "fermée");
    let p = center_of_the_text(&s, "Ouvrir");
    click(&mut s, p);
    assert!(ouvert.get());
    let couche = s.rects_of("Sheet")[0];
    assert_eq!(
        (couche.width(), couche.height()),
        (400.0, 300.0),
        "toute la fenêtre"
    );
    // The content is in the center.
    let bonjour = s.rects_of("Text")[s.texts().iter().position(|t| t == "Bonjour").unwrap()];
    assert!((bonjour.center().x - 200.0).abs() < 30.0 && (bonjour.center().y - 150.0).abs() < 40.0);
    // The button of the sheet answers.
    let p = center_of_the_text(&s, "Dans la feuille");
    click(&mut s, p);
    assert_eq!(clics.get(), 1);
    // Modal: a click outside the sheet closes nothing and does not reach the button below.
    click(&mut s, Point::new(20.0, 20.0));
    assert!(ouvert.get());
    // Échap ferme.
    escape(&mut s);
    assert!(!ouvert.get());
    assert_eq!(s.rects_of("Sheet")[0].width(), 0.0);
}

#[test]
fn the_popover_opens_under_the_view_and_closes_on_a_click_beside() {
    let (mut s, etat, clics) = with("popover");
    let ouvert = etat.get().unwrap();
    let p = center_of_the_text(&s, "Ouvrir");
    click(&mut s, p);
    assert!(ouvert.get());
    let bulle = s.rects_of("Popover")[0];
    let base = s.rects_of("popover")[0];
    assert!(bulle.width() > 0.0 && bulle.y() >= base.y(), "{bulle:?} {base:?}");
    // The button of the bubble answers without closing it.
    let p = center_of_the_text(&s, "Dans la feuille");
    click(&mut s, p);
    assert_eq!(clics.get(), 1);
    assert!(ouvert.get());
    // A click outside closes it.
    click(&mut s, Point::new(395.0, 295.0));
    assert!(!ouvert.get());
    assert_eq!(s.rects_of("Popover")[0].width(), 0.0);
    // Échap aussi.
    let p = center_of_the_text(&s, "Ouvrir");
    click(&mut s, p);
    assert!(ouvert.get());
    escape(&mut s);
    assert!(!ouvert.get());
}

#[test]
fn the_text_cursor_is_reported_to_place_a_completion() {
    // A completion: under the cursor of the `TextEditor`.
    let pos = Rc::new(Cell::new(None));
    let p2 = pos.clone();
    let mut s = surface(component(move || {
        let notes = State::new(String::new());
        let p3 = p2.clone();
        TextEditor(notes)
            .frame(300, 120)
            .on_cursor_change(move |c| p3.set(Some(c)))
    }));
    let zone = s.rects_of("TextEditor")[0];
    click(&mut s, Point::new(zone.x() + 10.0, zone.y() + 10.0));
    s.handle(InputEvent::Char('a'));
    s.frame();
    let c = pos.get().expect("curseur signalé");
    assert_eq!((c.line, c.column), (1, 2));
    assert!(c.rect.x() > zone.x());
}

#[test]
fn on_appear_and_on_change() {
    let log = Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let (l, etat): (_, Rc<Cell<Option<State<i32>>>>) = (log.clone(), Rc::new(Cell::new(None)));
    let e = etat.clone();
    let montrer: Rc<Cell<Option<State<bool>>>> = Rc::new(Cell::new(None));
    let m = montrer.clone();
    let mut s = surface(component(move || {
        let n = State::new(0);
        let visible = State::new(true);
        e.set(Some(n));
        m.set(Some(visible));
        let (a, b) = (l.clone(), l.clone());
        let valeur = n.get();
        let vue = Text(format!("n = {valeur}"))
            .on_appear(move || a.borrow_mut().push("apparu".into()))
            .on_change(valeur, move || b.borrow_mut().push(format!("change {valeur}")));
        VStack![if visible.get() { vue } else { Text("caché") }]
    }));
    s.frame();
    assert_eq!(
        *log.borrow(),
        ["apparu"],
        "apparu une fois, sans « change » au premier affichage"
    );
    let n = etat.get().unwrap();
    n.set(5);
    s.frame();
    s.frame();
    assert_eq!(*log.borrow(), ["apparu", "change 5"]);
    // One more frame without a change: nothing.
    s.frame();
    assert_eq!(log.borrow().len(), 2);
    // The view disappears then comes back: it appears again.
    let visible = montrer.get().unwrap();
    visible.set(false);
    s.frame();
    visible.set(true);
    s.frame();
    assert_eq!(
        log.borrow().iter().filter(|l| *l == "apparu").count(),
        2,
        "{:?}",
        log.borrow()
    );
}

#[test]
fn a_popover_too_tall_stays_in_the_window() {
    // The anchor in the middle of a window of 300: there are not 200 points either below or above.
    let s = surface(component(|| {
        let ouvert = State::new(true);
        VStack![
            Rectangle().frame(10, 130),
            Text("Ancre").popover(ouvert, Rectangle().frame(100, 200)),
            Spacer()
        ]
    }));
    let bulle = s.rects_of("Popover")[0];
    assert!(bulle.height() > 200.0, "{bulle:?}");
    assert!(bulle.y() >= 0.0 && bulle.max_y() <= 300.0, "{bulle:?}");
}
