//! Drag and drop, list moves and tooltips.

use std::cell::RefCell;
use std::rc::Rc;

use veka_foundation::Instant;
use veka_graphics::DrawCommand;
use veka_ui::prelude::*;
use veka_ui::{ExternalDrag, InputEvent, PointerButton};

type Log = Rc<RefCell<Vec<String>>>;

fn log() -> Log {
    Rc::new(RefCell::new(Vec::new()))
}

fn surface(view: Element) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    s
}

fn ev(s: &mut Surface, kind: &str, x: f32, y: f32) {
    let position = Point::new(x, y);
    let button = PointerButton::Primary;
    s.handle(match kind {
        "down" => InputEvent::PointerDown { position, button },
        "up" => InputEvent::PointerUp { position, button },
        _ => InputEvent::PointerMoved { position },
    });
    s.frame();
}

/// A source at the left, a destination at the right.
fn scene(l: &Log, kinds: &'static [&'static str]) -> Element {
    let (a, b) = (l.clone(), l.clone());
    HStack![spacing: 100;
        Text("source").frame(80, 80).draggable(Payload::new("demo/item", "hello").with(DragItem::text("hi"))),
        Rectangle().frame(80, 80).drop_destination_targeted(
            kinds,
            move |items, at| {
                let texts: Vec<_> = items.iter().map(|i| i.as_text().unwrap_or("?").to_string()).collect();
                a.borrow_mut().push(format!("drop {} at {} {}", texts.join(","), at.x, at.y));
            },
            move |t| b.borrow_mut().push(format!("targeted {t}")),
        ),
    ]
}

#[test]
fn glisser_une_vue_sur_une_destination() {
    let l = log();
    let mut s = surface(scene(&l, &["demo/item"]));
    let src = s.rects_of("draggable")[0].center();
    let dst = s.rects_of("dropDestination")[0];
    ev(&mut s, "down", src.x, src.y);
    ev(&mut s, "move", src.x + 10.0, src.y);
    // The dragged view follows in transparency.
    assert!(
        s.frame()
            .commands
            .iter()
            .any(|c| matches!(c, DrawCommand::PushLayer { opacity } if *opacity < 1.0))
    );
    ev(&mut s, "move", dst.x() + 10.0, dst.y() + 20.0);
    ev(&mut s, "up", dst.x() + 10.0, dst.y() + 20.0);
    assert_eq!(
        *l.borrow(),
        ["targeted true", "targeted false", "drop hello at 10 20"]
    );
}

#[test]
fn une_destination_refuse_les_autres_sortes() {
    let l = log();
    let mut s = surface(scene(&l, &["autre/sorte"]));
    let src = s.rects_of("draggable")[0].center();
    let dst = s.rects_of("dropDestination")[0].center();
    ev(&mut s, "down", src.x, src.y);
    ev(&mut s, "move", dst.x, dst.y);
    ev(&mut s, "up", dst.x, dst.y);
    assert!(l.borrow().is_empty());
}

#[test]
fn hors_de_la_fenetre_le_texte_part_vers_les_autres_apps() {
    let l = log();
    let mut s = surface(scene(&l, &["demo/item"]));
    let src = s.rects_of("draggable")[0].center();
    ev(&mut s, "down", src.x, src.y);
    ev(&mut s, "move", src.x + 10.0, src.y);
    ev(&mut s, "move", -20.0, src.y);
    let out = s.take_external_drag().expect("carried out");
    assert_eq!(out.items, vec![DragItem::text("hi")]);
    ev(&mut s, "up", -20.0, src.y);
    assert!(l.borrow().is_empty());
}

#[test]
fn un_fichier_depose_depuis_une_autre_app() {
    let l = log();
    let mut s = surface(scene(&l, &["file"]));
    let dst = s.rects_of("dropDestination")[0];
    let p = Point::new(dst.x() + 5.0, dst.y() + 6.0);
    let payload = Payload::files(["/tmp/a.png"]);
    assert!(!s.external_drag(ExternalDrag::Over {
        position: Point::new(1.0, 1.0),
        payload: payload.clone()
    }));
    assert!(s.external_drag(ExternalDrag::Over {
        position: p,
        payload: payload.clone()
    }));
    assert!(s.external_drag(ExternalDrag::Dropped { position: p, payload }));
    assert_eq!(
        *l.borrow(),
        ["targeted true", "targeted false", "drop /tmp/a.png at 5 6"]
    );
}

#[test]
fn deplacer_une_ligne_de_liste() {
    let moves = log();
    let m = moves.clone();
    let mut s = surface(
        List![ForEach(vec![1i64, 2, 3], |&i| Text(format!("Ligne {i}")).id(i))].on_move(
            move |keys, target, after| {
                m.borrow_mut()
                    .push(format!("{keys:?} -> {target:?} after {after}"));
            },
        ),
    );
    let rows = s.rects_of("ListRow");
    let (a, c) = (rows[0].center(), rows[2]);
    ev(&mut s, "down", a.x, a.y);
    ev(&mut s, "move", a.x, a.y + 10.0);
    ev(&mut s, "move", a.x, c.max_y() - 3.0);
    // The place where it goes shows.
    assert!(s.frame().commands.iter().any(|c| matches!(
        c,
        DrawCommand::FillShape {
            shape: Shape::Capsule,
            ..
        }
    )));
    ev(&mut s, "up", a.x, c.max_y() - 3.0);
    assert_eq!(*moves.borrow(), ["[Int(1)] -> Int(3) after true"]);
}

fn glyphs(s: &mut Surface) -> usize {
    s.draw_list()
        .commands
        .iter()
        .filter(|c| matches!(c, DrawCommand::Glyphs(_)))
        .count()
}

#[test]
fn une_infobulle_apres_un_moment() {
    let mut s = surface(Text("?").frame(60, 30).help("Explication"));
    let at = |s: &mut Surface, t: f64| s.set_now(Instant::from_nanos((t * 1e9) as u64));
    let r = s.rects_of("help")[0].center();
    at(&mut s, 1.0);
    ev(&mut s, "move", r.x, r.y);
    assert!(s.is_animating(), "waits for the delay");
    assert_eq!(glyphs(&mut s), 1);
    s.frame_at(Instant::from_nanos(2_000_000_000));
    assert_eq!(glyphs(&mut s), 2);
    assert!(!s.is_animating());
    // A click hides it.
    ev(&mut s, "down", r.x, r.y);
    assert_eq!(glyphs(&mut s), 1);
}
