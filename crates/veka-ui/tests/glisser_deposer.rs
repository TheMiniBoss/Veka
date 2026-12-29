//! Drag and drop, list moves and tooltips.

use std::cell::RefCell;
use std::rc::Rc;

use veka_foundation::Instant;
use veka_graphics::DrawCommand;
use veka_ui::prelude::*;
use veka_ui::{DropOffer, DropOperations, ExternalDrag, InputEvent, PointerButton};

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

fn press(s: &mut Surface, down: bool, button: PointerButton, x: f32, y: f32) {
    let position = Point::new(x, y);
    s.handle(if down {
        InputEvent::PointerDown { position, button }
    } else {
        InputEvent::PointerUp { position, button }
    });
    s.frame();
}

#[test]
fn un_clic_droit_qui_agit_sans_menu() {
    let l = log();
    let a = l.clone();
    let mut s = surface(
        Rectangle()
            .frame(200, 200)
            .gesture(
                SpatialTapGesture::new()
                    .buttons([PointerButton::Secondary])
                    .on_ended(move |v| {
                        a.borrow_mut().push(format!(
                            "{:?} shift {}",
                            v.button,
                            v.modifiers.contains(Modifiers::SHIFT)
                        ))
                    }),
            )
            .context_menu(vec![Button("Menu", || {})]),
    );
    let c = s.rects_of("gesture")[0].center();
    let avant = s.draw_list().commands.len();
    s.handle(InputEvent::Modifiers(Modifiers::SHIFT));
    press(&mut s, true, PointerButton::Secondary, c.x, c.y);
    press(&mut s, false, PointerButton::Secondary, c.x, c.y);
    assert_eq!(*l.borrow(), ["Secondary shift true"]);
    assert_eq!(
        s.draw_list().commands.len(),
        avant,
        "the context menu stays closed"
    );
    // The left button does not click it.
    ev(&mut s, "down", c.x, c.y);
    ev(&mut s, "up", c.x, c.y);
    assert_eq!(l.borrow().len(), 1);
}

#[test]
fn une_destination_refuse_selon_les_donnees() {
    let l = log();
    let (a, b) = (l.clone(), l.clone());
    let view = HStack![spacing: 100;
        Text("source").frame(80, 80).draggable(Payload::new("demo/item", "non")),
        Rectangle()
            .frame(80, 80)
            .drop_destination_targeted(
                &["demo/item"],
                move |_, _| a.borrow_mut().push("drop".into()),
                move |t| b.borrow_mut().push(format!("targeted {t}")),
            )
            .drop_accepts(|items, at| items[0].as_text() == Some("oui") && at.x >= 0.0),
    ];
    let mut s = surface(view);
    let src = s.rects_of("draggable")[0].center();
    let dst = s.rects_of("dropDestination")[0].center();
    ev(&mut s, "down", src.x, src.y);
    ev(&mut s, "move", src.x + 10.0, src.y);
    ev(&mut s, "move", dst.x, dst.y);
    ev(&mut s, "up", dst.x, dst.y);
    assert!(l.borrow().is_empty(), "{:?}", l.borrow());
}

#[test]
fn une_infobulle_qui_montre_une_vue() {
    let tip = HStack![spacing: 4; Circle().fill(Color::Red).frame(12, 12), Text("Ctrl+S")];
    let mut s = surface(Text("?").frame(60, 30).help_view(tip));
    let r = s.rects_of("help")[0].center();
    s.set_now(Instant::from_nanos(1_000_000_000));
    ev(&mut s, "move", r.x, r.y);
    let circles = |s: &mut Surface| {
        s.draw_list()
            .commands
            .iter()
            .filter(|c| {
                matches!(
                    c,
                    DrawCommand::FillShape {
                        shape: Shape::Circle,
                        ..
                    }
                )
            })
            .count()
    };
    assert_eq!(circles(&mut s), 0);
    assert_eq!(glyphs(&mut s), 1);
    s.frame_at(Instant::from_nanos(2_000_000_000));
    assert_eq!(circles(&mut s), 1);
    assert_eq!(glyphs(&mut s), 2);
    // The tip is not under the pointer: the view keeps its size.
    assert_eq!(s.rects_of("help")[0].size, Size::new(60.0, 30.0));
}

#[test]
fn une_etiquette_suit_le_curseur_sur_une_destination() {
    use veka_ui::views::DropHint;
    let l = log();
    let view = scene(&l, &["demo/item"]).drop_hint(|items, at| {
        let name = items[0].as_text().unwrap_or("?").to_string();
        Some(if at.y < 40.0 {
            DropHint::Label(format!("Attacher {name} à Pièce"))
        } else {
            DropHint::Refused(format!("{name} ne peut pas aller ici"))
        })
    });
    let mut s = surface(view);
    let src = s.rects_of("draggable")[0].center();
    let dst = s.rects_of("dropDestination")[0];
    ev(&mut s, "down", src.x, src.y);
    ev(&mut s, "move", src.x + 10.0, src.y);
    assert_eq!(s.drop_hint_shown(), None);
    ev(&mut s, "move", dst.x() + 10.0, dst.y() + 20.0);
    assert_eq!(
        s.drop_hint_shown(),
        Some(DropHint::Label("Attacher hello à Pièce".into()))
    );
    // The label is drawn as text near the pointer.
    let shown = s
        .frame()
        .commands
        .iter()
        .any(|c| matches!(c, DrawCommand::Glyphs(_)));
    assert!(shown);
    // Lower, it refuses, says why, and the drop does nothing.
    ev(&mut s, "move", dst.x() + 10.0, dst.y() + 60.0);
    assert_eq!(
        s.drop_hint_shown(),
        Some(DropHint::Refused("hello ne peut pas aller ici".into()))
    );
    ev(&mut s, "up", dst.x() + 10.0, dst.y() + 60.0);
    assert_eq!(*l.borrow(), ["targeted true", "targeted false"]);
    assert_eq!(s.drop_hint_shown(), None);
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

/// #19 of the KrampusEngine audit: Escape cancels a drag in progress, nothing is dropped.
#[test]
fn echap_annule_un_glisser() {
    let l = log();
    let mut s = surface(scene(&l, &["demo/item"]));
    let src = s.rects_of("draggable")[0].center();
    let dst = s.rects_of("dropDestination")[0];
    ev(&mut s, "down", src.x, src.y);
    ev(&mut s, "move", src.x + 10.0, src.y);
    ev(&mut s, "move", dst.x() + 10.0, dst.y() + 20.0);
    assert!(s.is_dragging());
    escape(&mut s);
    assert!(!s.is_dragging());
    // The pointer goes on and is released on the destination: no drop, no new drag.
    ev(&mut s, "move", dst.x() + 20.0, dst.y() + 20.0);
    ev(&mut s, "up", dst.x() + 20.0, dst.y() + 20.0);
    assert_eq!(*l.borrow(), ["targeted true", "targeted false"]);
}

/// #19: the app cancels the drag itself (`cancel_drag()`), from a callback of the drag.
#[test]
fn l_app_annule_un_glisser() {
    let l = log();
    let view = scene(&l, &["demo/item"]).on_drop_move(|_, at| {
        if at.x > 40.0 {
            cancel_drag();
        }
    });
    let mut s = surface(view);
    let src = s.rects_of("draggable")[0].center();
    let dst = s.rects_of("dropDestination")[0];
    ev(&mut s, "down", src.x, src.y);
    ev(&mut s, "move", src.x + 10.0, src.y);
    ev(&mut s, "move", dst.x() + 10.0, dst.y() + 20.0);
    assert!(s.is_dragging());
    ev(&mut s, "move", dst.x() + 50.0, dst.y() + 20.0);
    assert!(!s.is_dragging());
    ev(&mut s, "up", dst.x() + 50.0, dst.y() + 20.0);
    assert_eq!(*l.borrow(), ["targeted true", "targeted false"]);
}

/// #8: the destination reads the dragged items at each move (to draw a preview of the drop).
#[test]
fn la_destination_lit_le_contenu_glisse_pendant_le_deplacement() {
    let l = log();
    let m = l.clone();
    let view = scene(&l, &["demo/item"]).on_drop_move(move |items, at| {
        m.borrow_mut().push(format!(
            "move {} at {} {}",
            items[0].as_text().unwrap_or("?"),
            at.x,
            at.y
        ))
    });
    let mut s = surface(view);
    let src = s.rects_of("draggable")[0].center();
    let dst = s.rects_of("dropDestination")[0];
    ev(&mut s, "down", src.x, src.y);
    ev(&mut s, "move", src.x + 10.0, src.y);
    ev(&mut s, "move", dst.x() + 10.0, dst.y() + 20.0);
    ev(&mut s, "move", dst.x() + 30.0, dst.y() + 25.0);
    ev(&mut s, "up", dst.x() + 30.0, dst.y() + 25.0);
    assert_eq!(
        *l.borrow(),
        [
            "targeted true",
            "move hello at 10 20",
            "move hello at 30 25",
            "targeted false",
            "drop hello at 30 25"
        ]
    );
}

/// #16: a right click in a viewport selects the object under the pointer, then the context menu opens for it.
#[test]
fn un_clic_droit_selectionne_puis_ouvre_le_menu() {
    let choisi = Rc::new(RefCell::new(None::<State<String>>));
    let c = choisi.clone();
    let mut s = surface(component(move || {
        let selection = State::new("rien".to_string());
        *c.borrow_mut() = Some(selection);
        Rectangle()
            .frame(200, 200)
            .on_right_click(move |p| selection.set(if p.x < 100.0 { "Lampe" } else { "Caméra" }.into()))
            .context_menu(vec![Button(format!("Supprimer {}", selection.get()), || {})])
    }));
    let r = s.rects_of("onRightClick")[0];
    // Closed: the item is not shown.
    let closed = s
        .rects_of("Text")
        .into_iter()
        .zip(s.texts())
        .find(|(_, t)| t == "Supprimer rien");
    assert!(closed.is_some_and(|(r, _)| r.width() == 0.0));
    press(
        &mut s,
        true,
        PointerButton::Secondary,
        r.x() + 150.0,
        r.y() + 50.0,
    );
    press(
        &mut s,
        false,
        PointerButton::Secondary,
        r.x() + 150.0,
        r.y() + 50.0,
    );
    let sel = choisi.borrow().unwrap();
    assert_eq!(sel.get(), "Caméra");
    // The menu is open and shows the object just selected.
    let texts = s.texts();
    assert!(texts.iter().any(|t| t == "Supprimer Caméra"), "{texts:?}");
    let shown = s
        .rects_of("Text")
        .into_iter()
        .zip(texts)
        .find(|(_, t)| t == "Supprimer Caméra");
    assert!(shown.is_some_and(|(r, _)| r.width() > 0.0));
}

#[test]
fn a_button_in_a_draggable_view_starts_the_drag_once_the_pointer_moves() {
    let l = log();
    let a = l.clone();
    let mut s = surface(
        HStack![
            Button("Name", move || a.borrow_mut().push("clicked".into())).button_style(ButtonStyle::Plain),
            Text("detail"),
        ]
        .draggable(Payload::new("demo/item", "hello")),
    );
    let b = s.rects_of("Button")[0].center();
    ev(&mut s, "down", b.x, b.y);
    ev(&mut s, "move", b.x + 12.0, b.y);
    assert!(s.is_dragging());
    ev(&mut s, "up", b.x + 40.0, b.y);
    assert!(l.borrow().is_empty(), "{:?}", l.borrow());
    // A click without moving is still a click.
    ev(&mut s, "down", b.x, b.y);
    ev(&mut s, "up", b.x, b.y);
    assert_eq!(*l.borrow(), ["clicked"]);
}

/// A source that can be moved or linked, and a destination with these `operations`.
fn operations_scene(
    l: &Log,
    source: &'static [DropOperation],
    destination: Option<&'static [DropOperation]>,
) -> Element {
    let (a, b) = (l.clone(), l.clone());
    let target = Rectangle()
        .frame(80, 80)
        .drop_destination(&["text", "file"], move |_, _| {
            a.borrow_mut().push(format!("drop {}", drop_operation().name()));
        });
    HStack![spacing: 100;
        Text("source")
            .frame(80, 80)
            .draggable(Payload::text("hi"))
            .drag_operations(source)
            .on_drag_ended(move |o| {
                b.borrow_mut().push(format!("ended {}", o.map_or("none", |o| o.name())));
            }),
        match destination {
            Some(o) => target.drop_operations(o),
            None => target,
        }
        .drop_hint(|_, _| Some(DropHint::Label(drop_operation().name().into()))),
    ]
}

/// Drags the source over the destination, holding `keys`, and drops it there.
fn drag_with(s: &mut Surface, keys: Modifiers) -> Option<DropHint> {
    let src = s.rects_of("draggable")[0].center();
    let dst = s.rects_of("dropDestination")[0].center();
    ev(s, "down", src.x, src.y);
    ev(s, "move", src.x + 10.0, src.y);
    ev(s, "move", dst.x, dst.y);
    s.handle(InputEvent::Modifiers(keys));
    let hint = s.drop_hint_shown();
    ev(s, "up", dst.x, dst.y);
    s.handle(InputEvent::Modifiers(Modifiers::NONE));
    hint
}

#[test]
fn a_drop_moves_or_links_and_the_source_learns_it() {
    use DropOperation::{Copy, Link, Move};
    // The keys that ask for a link on every system.
    let link = if cfg!(target_os = "macos") {
        Modifiers::CONTROL
    } else {
        Modifiers::ALT
    };
    let l = log();
    let mut s = surface(operations_scene(&l, &[Move, Link], Some(&[Copy, Move, Link])));
    drag_with(&mut s, Modifiers::NONE);
    assert_eq!(l.take(), ["drop move", "ended move"]);
    // The keys pressed over the destination change the operation, and its label, without a move of the pointer.
    assert_eq!(drag_with(&mut s, link), Some(DropHint::Label("link".into())));
    assert_eq!(l.take(), ["drop link", "ended link"]);
    // Cancelled.
    let src = s.rects_of("draggable")[0].center();
    ev(&mut s, "down", src.x, src.y);
    ev(&mut s, "move", src.x + 10.0, src.y);
    assert!(s.cancel_drag());
    assert_eq!(l.take(), ["ended none"]);
}

#[test]
fn a_drop_copies_unless_both_sides_say_otherwise() {
    use DropOperation::{Copy, Move};
    let l = log();
    // The destination says nothing: a copy, even if the source can be moved.
    let mut s = surface(operations_scene(&l, &[Move, Copy], None));
    drag_with(&mut s, Modifiers::NONE);
    assert_eq!(l.take(), ["drop copy", "ended copy"]);
    // Nothing in common: refused.
    let mut s = surface(operations_scene(&l, &[Copy], Some(&[Move])));
    drag_with(&mut s, Modifiers::NONE);
    assert_eq!(l.take(), ["ended none"]);
}

#[test]
fn operations_go_to_and_come_from_other_apps() {
    use DropOperation::{Copy, Link, Move};
    let l = log();
    let mut s = surface(operations_scene(&l, &[Move, Copy], Some(&[Move, Copy])));
    let src = s.rects_of("draggable")[0].center();
    ev(&mut s, "down", src.x, src.y);
    ev(&mut s, "move", src.x + 10.0, src.y);
    ev(&mut s, "move", -20.0, src.y);
    assert!(s.take_external_drag().is_some());
    assert_eq!(s.external_drag_operations(), Move | Copy);
    assert!(l.borrow().is_empty(), "it goes on in the system");
    s.external_drag_ended(Some(Move));
    s.external_drag_ended(None);
    assert_eq!(l.take(), ["ended move"], "told once");

    let position = s.rects_of("dropDestination")[0].center();
    let payload = Payload::files(["/tmp/a.png"]);
    let over = ExternalDrag::Over {
        position,
        payload: payload.clone(),
    };
    let mut offer = DropOffer {
        allowed: DropOperations::ALL,
        requested: None,
    };
    assert_eq!(s.external_drag_offer(over.clone(), offer), Some(Move));
    offer.requested = Some(Copy);
    assert_eq!(s.external_drag_offer(over.clone(), offer), Some(Copy));
    offer.allowed = Link.into();
    assert_eq!(s.external_drag_offer(over, offer), None);
    offer.allowed = DropOperations::ALL;
    let dropped = ExternalDrag::Dropped { position, payload };
    assert_eq!(s.external_drag_offer(dropped, offer), Some(Copy));
    assert_eq!(l.take(), ["drop copy"]);
}

#[test]
fn a_destination_chooses_for_each_drag() {
    let l = log();
    let a = l.clone();
    let mut s = surface(
        Rectangle()
            .frame(200, 80)
            .drop_destination(&["file"], move |_, _| {
                a.borrow_mut().push(drop_operation().name().into())
            })
            .drop_operation(|p| {
                let same_disk = p.items[0].as_text()?.starts_with("/a/");
                Some(match p.offer.requested {
                    Some(o) => o,
                    None if same_disk => DropOperation::Move,
                    None => DropOperation::Copy,
                })
            }),
    );
    let position = s.rects_of("dropDestination")[0].center();
    let offer = DropOffer {
        allowed: DropOperations::ALL,
        requested: None,
    };
    for path in ["/a/x", "/b/x"] {
        let payload = Payload::files([path]);
        s.external_drag_offer(ExternalDrag::Dropped { position, payload }, offer);
    }
    assert_eq!(l.take(), ["move", "copy"]);
}
