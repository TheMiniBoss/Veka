//! The 9th KrampusEngine audit: a slider whose value can be typed (#4), theme colors per state of the
//! slider knob and the scroll thumb (#10), table grid lines (#2), a help on a submenu row (#5), a context
//! menu opened on release or by the app, with a callback that can refuse (#16).

use std::cell::Cell;
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(view: impl View + 'static) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    s
}

fn ev(s: &mut Surface, e: InputEvent) {
    s.handle(e);
    s.frame();
}

fn button(s: &mut Surface, down: bool, button: PointerButton, p: Point) {
    ev(
        s,
        if down {
            InputEvent::PointerDown { position: p, button }
        } else {
            InputEvent::PointerUp { position: p, button }
        },
    );
}

fn moved(s: &mut Surface, p: Point) {
    ev(s, InputEvent::PointerMoved { position: p });
}

fn key(s: &mut Surface, k: KeyEquivalent) {
    ev(
        s,
        InputEvent::Key {
            key: k,
            modifiers: Modifiers::NONE,
            pressed: true,
            repeat: false,
        },
    );
}

fn typed(s: &mut Surface, text: &str) {
    for c in text.chars() {
        ev(s, InputEvent::Char(c));
    }
}

type Handed<T> = Rc<Cell<Option<State<T>>>>;

fn slider(cell: &Handed<f64>) -> impl Fn() -> Element + 'static {
    let c = cell.clone();
    move || {
        let v = State::new(50.0);
        c.set(Some(v));
        Slider(v, 0.0..=100.0).exact_entry(true).frame_width(200)
    }
}

#[test]
fn un_clic_immobile_sur_le_curseur_ouvre_la_saisie() {
    let cell: Handed<f64> = Rc::new(Cell::new(None));
    let mut s = surface(component(slider(&cell)));
    let v = cell.get().unwrap();
    let r = s.rects_of("Slider")[0];
    let p = Point::new(r.x() + 20.0, r.center().y);
    // A click without moving: the value stays, a field opens with the focus.
    button(&mut s, true, PointerButton::Primary, p);
    assert_eq!(v.get(), 50.0, "the press does not move the value");
    button(&mut s, false, PointerButton::Primary, p);
    assert_eq!(v.get(), 50.0);
    assert!(s.rects_of("Slider").is_empty(), "the field replaces the slider");
    assert_eq!(s.rects_of("TextField").len(), 1);
    // Typed and validated with Enter.
    ev(
        &mut s,
        InputEvent::Key {
            key: KeyEquivalent::Character('a'),
            modifiers: Modifiers::COMMAND,
            pressed: true,
            repeat: false,
        },
    );
    typed(&mut s, "72.5");
    key(&mut s, KeyEquivalent::Enter);
    assert_eq!(v.get(), 72.5);
    assert_eq!(s.rects_of("Slider").len(), 1, "back to the slider");

    // Escape gives the value back.
    let r = s.rects_of("Slider")[0];
    let p = Point::new(r.x() + 20.0, r.center().y);
    button(&mut s, true, PointerButton::Primary, p);
    button(&mut s, false, PointerButton::Primary, p);
    ev(
        &mut s,
        InputEvent::Key {
            key: KeyEquivalent::Character('a'),
            modifiers: Modifiers::COMMAND,
            pressed: true,
            repeat: false,
        },
    );
    typed(&mut s, "10");
    key(&mut s, KeyEquivalent::Escape);
    assert_eq!(v.get(), 72.5);
    assert_eq!(s.rects_of("Slider").len(), 1, "back to the slider");

    // Dragging still moves the knob.
    let r = s.rects_of("Slider")[0];
    let from = Point::new(r.center().x, r.center().y);
    button(&mut s, true, PointerButton::Primary, from);
    moved(&mut s, Point::new(r.max_x(), r.center().y));
    button(
        &mut s,
        false,
        PointerButton::Primary,
        Point::new(r.max_x(), r.center().y),
    );
    assert_eq!(v.get(), 100.0);
    assert_eq!(s.rects_of("Slider").len(), 1, "no field after a drag");
}

const ROUGE: Color = Color::rgb(1.0, 0.0, 0.0);
const VERT: Color = Color::rgb(0.0, 1.0, 0.0);

fn fills(s: &mut Surface) -> Vec<Color> {
    s.frame()
        .commands
        .iter()
        .filter_map(|c| match c {
            veka_graphics::DrawCommand::FillShape {
                paint: Paint::Solid(c),
                ..
            } => Some(Color::rgb(c.r, c.g, c.b)),
            _ => None,
        })
        .collect()
}

/// #10: the knob of a slider takes the theme's color per state.
#[test]
fn le_bouton_du_curseur_prend_la_couleur_de_son_etat() {
    use veka_colora::ControlState;
    let theme = Theme::new("États")
        .state_color(Token::SliderKnob, ControlState::Hovered, VERT, VERT)
        .state_color(Token::SliderKnob, ControlState::Pressed, ROUGE, ROUGE);
    let mut s = surface(component(move || {
        let v = State::new(0.5);
        Slider(v, 0.0..=1.0).frame_width(200).theme(theme.clone())
    }));
    assert!(!fills(&mut s).contains(&ROUGE));
    let r = s.rects_of("Slider")[0];
    moved(&mut s, r.center());
    assert!(fills(&mut s).contains(&VERT));
    button(&mut s, true, PointerButton::Primary, r.center());
    assert!(fills(&mut s).contains(&ROUGE));
    // Held for long, the knob is matter: the color stays under it.
    for i in 1..=60 {
        s.frame_at(veka_foundation::Instant::from_nanos(i * 16_000_000));
    }
    assert!(fills(&mut s).contains(&ROUGE));
}

/// #10: the scroll thumb takes `ScrollThumb` and its states.
#[test]
fn la_poignee_de_defilement_prend_le_theme() {
    use veka_colora::ControlState;
    let theme = Theme::new("Défilement")
        .color(Token::ScrollThumb, VERT, VERT)
        .state_color(Token::ScrollThumb, ControlState::Hovered, ROUGE, ROUGE);
    let mut s = surface(
        ScrollView![Rectangle().frame(100, 2000)]
            .frame(200, 200)
            .theme(theme),
    );
    let r = s.rects_of("ScrollView")[0];
    moved(&mut s, r.center());
    ev(
        &mut s,
        InputEvent::Scroll {
            position: r.center(),
            delta: Vector::new(0.0, -40.0),
            phase: ScrollPhase::Changed,
        },
    );
    let f = fills(&mut s);
    assert!(f.contains(&VERT), "{f:?}");
    // Over the thumb: hovered.
    moved(&mut s, Point::new(r.max_x() - 3.0, r.y() + 20.0));
    let f = fills(&mut s);
    assert!(f.contains(&ROUGE), "{f:?}");
}

#[derive(Clone)]
struct Ligne {
    nom: &'static str,
}

/// #2: lines between the cells, independent of the alternating rows.
#[test]
fn des_filets_entre_les_cellules() {
    let table = |v: bool, h: bool| {
        Table(
            vec![Ligne { nom: "a" }, Ligne { nom: "b" }],
            |l: &Ligne| Key::from(l.nom),
            vec![
                TableColumn("Nom", |l: &Ligne| Text(l.nom)),
                TableColumn("Taille", |_: &Ligne| Text("1")),
                TableColumn("Sorte", |_: &Ligne| Text("x")),
            ],
        )
        .alternating_rows(false)
        .grid_lines(v, h)
    };
    let count = |v: bool, h: bool| {
        let mut s = surface(table(v, h));
        fills(&mut s).len()
    };
    let none = count(false, false);
    // Two vertical lines in the header and in each of the 2 rows.
    assert_eq!(count(true, false), none + 6);
    // A line under each of the 2 rows.
    assert_eq!(count(false, true), none + 2);
    assert_eq!(count(true, true), none + 8);
}

/// #5: a `.help` on a submenu row stays on the row.
#[test]
fn une_aide_sur_un_sous_menu() {
    let s = surface(Menu(
        "Objet",
        vec![
            Menu("Couleur", vec![Button("Rouge", || {})]).help("Change la couleur"),
            Button("Dupliquer", || {}).help("Copie l'objet"),
        ],
    ));
    assert_eq!(s.rects_of("Submenu").len(), 1);
    assert_eq!(s.rects_of("help").len(), 2);
}

/// #16: the context menu opens on release if the pointer stayed; a drag with the right button opens none;
/// `.context_menu_accepts` refuses; the app opens it itself.
#[test]
fn un_menu_contextuel_au_relachement() {
    let ouvert = |s: &Surface| {
        s.rects_of("Text")
            .into_iter()
            .zip(s.texts())
            .any(|(r, t)| t == "Supprimer" && r.width() > 0.0)
    };
    let taps = Rc::new(Cell::new(0));
    let o = taps.clone();
    let mut s = surface(
        Rectangle()
            .frame(200, 200)
            .gesture(
                SpatialTapGesture::new()
                    .buttons([PointerButton::Secondary])
                    .on_ended(move |_| o.set(o.get() + 1)),
            )
            .context_menu_accepts(|p| p.x < 150.0)
            .context_menu(vec![Button("Supprimer", || {})])
            .context_menu_on_release(true),
    );
    let r = s.rects_of("contextMenuAccepts")[0];
    let p = Point::new(r.x() + 50.0, r.y() + 50.0);
    // Pressed: nothing yet.
    button(&mut s, true, PointerButton::Secondary, p);
    assert!(!ouvert(&s));
    button(&mut s, false, PointerButton::Secondary, p);
    assert!(
        ouvert(&s),
        "opens on release, even with a gesture that takes the button"
    );
    assert_eq!(taps.get(), 1);
    // Closed by a click elsewhere.
    button(&mut s, true, PointerButton::Primary, Point::new(390.0, 290.0));
    button(&mut s, false, PointerButton::Primary, Point::new(390.0, 290.0));
    assert!(!ouvert(&s));
    // A drag with the right button (an orbit), no menu.
    button(&mut s, true, PointerButton::Secondary, p);
    moved(&mut s, Point::new(p.x + 30.0, p.y));
    button(
        &mut s,
        false,
        PointerButton::Secondary,
        Point::new(p.x + 30.0, p.y),
    );
    assert!(!ouvert(&s));
    // Refused there.
    let q = Point::new(r.x() + 180.0, r.y() + 50.0);
    button(&mut s, true, PointerButton::Secondary, q);
    button(&mut s, false, PointerButton::Secondary, q);
    assert!(!ouvert(&s));
    // Opened by the app.
    assert!(s.open_context_menu_at(Some(p)));
    s.frame();
    assert!(ouvert(&s));
}
