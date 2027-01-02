//! The 9th KrampusEngine audit in `.vk`: a slider whose value can be typed, table grid lines, theme
//! colors of the slider knob per state, a context menu on release, `.contextMenuAccepts` and
//! `openContextMenu()`.

use veka_lang::Program;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(src: &str) -> (Program, Surface) {
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    (p, s)
}

fn ev(s: &mut Surface, e: InputEvent) {
    s.handle(e);
    s.frame();
}

fn press(s: &mut Surface, button: PointerButton, p: Point) {
    ev(s, InputEvent::PointerDown { position: p, button });
    ev(s, InputEvent::PointerUp { position: p, button });
}

fn shown(s: &Surface, text: &str) -> bool {
    s.rects_of("Text")
        .into_iter()
        .zip(s.texts())
        .any(|(r, t)| t == text && r.width() > 0.0)
}

#[test]
fn curseur_a_saisir_et_filets_en_vk() {
    let (_p, mut s) = surface(
        "view Vue {
    @State var v = 5
    let lignes = [{ nom: \"a\" }, { nom: \"b\" }]
    VStack {
        Text(\"v \\(v)\")
        Slider(value: $v, in: 0...10, exactEntry: true)
            .frame(width: 200)
        Table(lignes, id: .nom, gridLines: .both) {
            TableColumn(\"Nom\", value: .nom)
            TableColumn(\"Autre\", value: .nom)
        }
    }
}",
    );
    assert_eq!(s.texts()[0], "v 5");
    let r = s.rects_of("Slider")[0];
    press(
        &mut s,
        PointerButton::Primary,
        Point::new(r.x() + 10.0, r.center().y),
    );
    assert_eq!(s.texts()[0], "v 5");
    assert!(s.rects_of("Slider").is_empty());
    ev(
        &mut s,
        InputEvent::Key {
            key: KeyEquivalent::Character('a'),
            modifiers: Modifiers::COMMAND,
            pressed: true,
            repeat: false,
        },
    );
    for c in "7".chars() {
        ev(&mut s, InputEvent::Char(c));
    }
    ev(
        &mut s,
        InputEvent::Key {
            key: KeyEquivalent::Enter,
            modifiers: Modifiers::NONE,
            pressed: true,
            repeat: false,
        },
    );
    assert_eq!(s.texts()[0], "v 7");
    assert_eq!(s.rects_of("Slider").len(), 1);
    assert_eq!(s.rects_of("tableGridLines").len(), 1);
}

#[test]
fn menu_contextuel_au_relachement_en_vk() {
    let (_p, mut s) = surface(
        "view Vue {
    @State var choix = \"rien\"
    VStack {
        Text(\"choix \\(choix)\")
        Rectangle()
            .frame(width: 200, height: 100)
            .onRightClick { location in choix = \"objet\" }
            .contextMenuAccepts { location in location.x < 150 }
            .onTapGesture { openContextMenu() }
            .contextMenu(onRelease: true) {
                Button(\"Supprimer \\(choix)\") {}
            }
    }
}",
    );
    let r = s.rects_of("contextMenuAccepts")[0];
    let p = Point::new(r.x() + 50.0, r.center().y);
    ev(
        &mut s,
        InputEvent::PointerDown {
            position: p,
            button: PointerButton::Secondary,
        },
    );
    assert!(!shown(&s, "Supprimer objet"));
    ev(
        &mut s,
        InputEvent::PointerUp {
            position: p,
            button: PointerButton::Secondary,
        },
    );
    assert!(shown(&s, "Supprimer objet"), "{:?}", s.texts());
    // Closed, then refused where `contextMenuAccepts` says no.
    press(&mut s, PointerButton::Primary, Point::new(390.0, 290.0));
    assert!(!shown(&s, "Supprimer objet"));
    press(
        &mut s,
        PointerButton::Secondary,
        Point::new(r.x() + 180.0, r.center().y),
    );
    assert!(!shown(&s, "Supprimer objet"));
    // `openContextMenu()` from a tap: under the pointer.
    ev(&mut s, InputEvent::PointerMoved { position: p });
    press(&mut s, PointerButton::Primary, p);
    assert!(shown(&s, "Supprimer objet"), "{:?}", s.texts());
}

#[test]
fn bouton_de_curseur_par_etat_en_vk() {
    let (_p, mut s) = surface(
        "theme Etats {
    SliderKnob.Pressed: #FF0000
    ScrollThumb: #00FF00
}

view Vue {
    @State var v = 0.5
    VStack {
        Slider(value: $v)
            .frame(width: 200)
    }
    .theme(Etats)
}",
    );
    let red = |s: &mut Surface| {
        s.frame().commands.iter().any(|c| {
            // The held knob becomes transparent matter: the color keeps its hue.
            matches!(c, veka_graphics::DrawCommand::FillShape { paint: veka_ui::Paint::Solid(c), .. }
                if (c.r, c.g, c.b) == (1.0, 0.0, 0.0))
        })
    };
    assert!(!red(&mut s));
    let r = s.rects_of("Slider")[0];
    ev(
        &mut s,
        InputEvent::PointerDown {
            position: r.center(),
            button: PointerButton::Primary,
        },
    );
    assert!(red(&mut s));
}
