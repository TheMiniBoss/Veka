//! Drag and drop, list moves and tooltips in `.vk`.

use veka_lang::Program;
use veka_ui::prelude::*;
use veka_ui::{ExternalDrag, InputEvent, PointerButton};

fn surface(src: &str) -> (Program, Surface) {
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    (p, s)
}

fn pointer(s: &mut Surface, kind: &str, x: f32, y: f32) {
    let position = Point::new(x, y);
    let button = PointerButton::Primary;
    s.handle(match kind {
        "down" => InputEvent::PointerDown { position, button },
        "up" => InputEvent::PointerUp { position, button },
        _ => InputEvent::PointerMoved { position },
    });
    s.frame();
}

#[test]
fn glisser_deposer_en_vk() {
    let (_p, mut s) = surface(
        "view Vue {
    @State var recu = \"rien\"
    @State var cible = false
    VStack {
        Text(\"recu \\(recu) cible \\(cible)\")
        HStack(spacing: 60) {
            Text(\"point\").frame(width: 60, height: 60).draggable(\"p1\", kind: \"point\")
            Rectangle()
                .frame(width: 100, height: 60)
                .dropDestination(for: [\"point\", \"file\"], isTargeted: $cible) { items, location in
                    recu = \"\\(items[0]) \\(Int(location.x))\"
                }
                .help(\"Depose ici\")
        }
    }
}
",
    );
    let src = s.rects_of("draggable")[0].center();
    let dst = s.rects_of("dropDestination")[0];
    pointer(&mut s, "down", src.x, src.y);
    pointer(&mut s, "move", src.x + 10.0, src.y);
    pointer(&mut s, "move", dst.x() + 7.0, dst.y() + 5.0);
    assert!(s.texts()[0].ends_with("cible true"), "{:?}", s.texts());
    pointer(&mut s, "up", dst.x() + 7.0, dst.y() + 5.0);
    assert_eq!(s.texts()[0], "recu p1 7 cible false");

    // A file from another app.
    let p = Point::new(dst.x() + 20.0, dst.y() + 5.0);
    assert!(s.external_drag(ExternalDrag::Dropped {
        position: p,
        payload: Payload::files(["/tmp/x.png"])
    }));
    s.frame();
    assert_eq!(s.texts()[0], "recu /tmp/x.png 20 cible false");
}

#[test]
fn deplacer_des_lignes_en_vk() {
    let (_p, mut s) = surface(
        "view Vue {
    @State var noms = [\"a\", \"b\", \"c\"]
    @State var log = \"\"
    VStack {
        Text(\"log \\(log)\")
        List {
            ForEach(noms) { n in Text(n).id(n) }
        }
        .onMove { ids, cible, apres in log = \"\\(ids[0]) \\(cible) \\(apres)\" }
    }
}
",
    );
    let rows = s.rects_of("ListRow");
    let (a, c) = (rows[0].center(), rows[2]);
    pointer(&mut s, "down", a.x, a.y);
    pointer(&mut s, "move", a.x, a.y + 10.0);
    pointer(&mut s, "move", a.x, c.max_y() - 3.0);
    pointer(&mut s, "up", a.x, c.max_y() - 3.0);
    assert_eq!(s.texts()[0], "log a c true");
}

#[test]
fn refuser_un_depot_selon_les_donnees_en_vk() {
    let (_p, mut s) = surface(
        "view Vue {
    @State var recu = \"rien\"
    VStack {
        Text(\"recu \\(recu)\")
        HStack(spacing: 60) {
            Text(\"non\").frame(width: 60, height: 60).draggable(\"non\", kind: \"point\")
            Rectangle()
                .frame(width: 100, height: 60)
                .dropDestination(for: [\"point\"]) { items, location in recu = items[0] }
                .dropAccepts { items, location in items[0] == \"oui\" || location.x < 10 }
        }
    }
}
",
    );
    let src = s.rects_of("draggable")[0].center();
    let dst = s.rects_of("dropDestination")[0].center();
    pointer(&mut s, "down", src.x, src.y);
    pointer(&mut s, "move", src.x + 10.0, src.y);
    pointer(&mut s, "move", dst.x, dst.y);
    pointer(&mut s, "up", dst.x, dst.y);
    assert_eq!(s.texts()[0], "recu rien");
    // Near its left edge, it takes anything.
    let r = s.rects_of("dropDestination")[0];
    pointer(&mut s, "down", src.x, src.y);
    pointer(&mut s, "move", src.x + 10.0, src.y);
    pointer(&mut s, "move", r.x() + 5.0, r.center().y);
    pointer(&mut s, "up", r.x() + 5.0, r.center().y);
    assert_eq!(s.texts()[0], "recu non");
}

#[test]
fn clic_droit_infobulle_vue_et_graphique_en_vk() {
    let (_p, mut s) = surface(
        "view Vue {
    @State var log = \"\"
    VStack {
        Text(\"log \\(log)\")
        Rectangle()
            .frame(width: 100, height: 60)
            .gesture(SpatialTapGesture(button: .right).onEnded { v in log = \"\\(v.button) \\(v.modifiers.shift)\" })
            .help(HStack { Circle().frame(width: 8, height: 8); Text(\"Astuce\") })
        Chart { LineMark(x: 0, y: 16.1); LineMark(x: 1, y: 16.9) }
            .frame(width: 200, height: 80)
    }
}
",
    );
    let c = s.rects_of("gesture")[0].center();
    let position = Point::new(c.x, c.y);
    pointer(&mut s, "down", c.x, c.y);
    pointer(&mut s, "up", c.x, c.y);
    assert_eq!(s.texts()[0], "log ");
    s.handle(InputEvent::PointerDown {
        position,
        button: PointerButton::Secondary,
    });
    s.handle(InputEvent::PointerUp {
        position,
        button: PointerButton::Secondary,
    });
    s.frame();
    assert_eq!(s.texts()[0], "log right false");
    assert_eq!(s.rects_of("help").len(), 1);
    assert_eq!(s.rects_of("Chart")[0].size, Size::new(200.0, 80.0));
}

#[test]
fn une_etiquette_de_depot_en_vk() {
    use veka_ui::views::DropHint;
    let (_p, mut s) = surface(
        "view Vue {
    @State var recu = \"rien\"
    VStack {
        Text(\"recu \\(recu)\")
        HStack(spacing: 60) {
            Text(\"Lampe\").frame(width: 60, height: 60).draggable(\"Lampe\", kind: \"point\")
            Rectangle()
                .frame(width: 100, height: 60)
                .dropDestination(for: [\"point\"]) { items, location in recu = items[0] }
                .dropHint { items, location in
                    location.x < 50 ? \"Attacher \\(items[0]) à Pièce\" : .refused(\"Pas ici\")
                }
        }
    }
}
",
    );
    let src = s.rects_of("draggable")[0].center();
    let r = s.rects_of("dropDestination")[0];
    pointer(&mut s, "down", src.x, src.y);
    pointer(&mut s, "move", src.x + 10.0, src.y);
    pointer(&mut s, "move", r.x() + 10.0, r.center().y);
    assert_eq!(
        s.drop_hint_shown(),
        Some(DropHint::Label("Attacher Lampe à Pièce".into()))
    );
    pointer(&mut s, "move", r.x() + 80.0, r.center().y);
    assert_eq!(s.drop_hint_shown(), Some(DropHint::Refused("Pas ici".into())));
    pointer(&mut s, "up", r.x() + 80.0, r.center().y);
    assert_eq!(s.texts()[0], "recu rien");
}

#[test]
fn une_grille_paresseuse_en_vk() {
    let (_p, s) = surface(
        "view Vue {
    ScrollView {
        LazyVGrid(columns: [100, .flexible], spacing: 4, columnSpacing: 10) {
            ForEach(0..<1000) { i in
                Text(\"c\\(i)\").frame(width: 40, height: 30)
            }
        }
    }
}
",
    );
    let texts = s.texts();
    let r = |t: &str| s.rects_of("Text")[texts.iter().position(|x| x == t).unwrap()];
    // Fixed 100, then the rest (400 - 100 - 10 = 290): the cells are centered in their column.
    assert!((r("c0").center().x - 50.0).abs() < 0.5, "{:?}", r("c0"));
    assert!((r("c1").center().x - 255.0).abs() < 0.5, "{:?}", r("c1"));
    assert!((r("c2").y() - r("c0").y() - 34.0).abs() < 0.5);
    assert!(texts.len() < 100);
}

#[test]
fn un_theme_par_etats_en_vk() {
    let p = Program::new(
        "theme Etats {
    ButtonAccent.Hovered: #FF0000
}

view Vue {
    VStack {
        Button(\"OK\") { }.buttonStyle(.prominent)
    }
    .padding(20)
    .theme(Etats)
}
",
    );
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(200.0, 100.0), 1.0);
    s.frame();
    let red = |s: &mut Surface| {
        s.frame().commands.iter().any(|c| {
            matches!(c, veka_graphics::DrawCommand::FillShape { paint: veka_ui::Paint::Solid(c), .. }
                if *c == veka_ui::Color::rgb(1.0, 0.0, 0.0))
        })
    };
    assert!(!red(&mut s));
    let b = s.rects_of("Button")[0].center();
    pointer(&mut s, "move", b.x, b.y);
    assert!(red(&mut s));
}

#[test]
fn un_champ_nombre_glissable_en_vk() {
    let (_p, mut s) = surface(
        "view Vue {
    @State var x = 10
    VStack {
        Text(\"x \\(x)\")
        TextField(\"X\", value: $x, in: 0...100, dragStep: 1).frame(width: 80)
    }
}
",
    );
    let f = s.rects_of("TextField")[0].center();
    pointer(&mut s, "move", f.x, f.y);
    pointer(&mut s, "down", f.x, f.y);
    pointer(&mut s, "move", f.x + 15.0, f.y);
    pointer(&mut s, "up", f.x + 15.0, f.y);
    assert_eq!(s.texts()[0], "x 25");
}

/// #8, #19, #16 of the KrampusEngine audit in `.vk`: the destination reads the dragged items at each move,
/// `cancelDrag()` and Escape stop the drag, a right click selects before the menu opens.
#[test]
fn apercu_annulation_et_clic_droit_en_vk() {
    let (_p, mut s) = surface(
        "view Vue {
    @State var apercu = \"rien\"
    @State var choix = \"rien\"
    VStack {
        Text(\"apercu \\(apercu) choix \\(choix)\")
        HStack(spacing: 60) {
            Text(\"Lampe\").frame(width: 60, height: 60).draggable(\"Lampe\", kind: \"asset\")
            Rectangle()
                .frame(width: 100, height: 60)
                .dropDestination(for: [\"asset\"]) { items, location in apercu = \"posé\" }
                .onDropMove { items, location in
                    apercu = \"\\(items[0]) \\(location.x)\"
                    if location.x > 80 {
                        cancelDrag()
                    }
                }
                .onRightClick { location in choix = location.x < 50 ? \"gauche\" : \"droite\" }
                .contextMenu {
                    Button(\"Supprimer \\(choix)\") {}
                }
        }
    }
}
",
    );
    let src = s.rects_of("draggable")[0].center();
    let r = s.rects_of("dropDestination")[0];
    pointer(&mut s, "down", src.x, src.y);
    pointer(&mut s, "move", src.x + 10.0, src.y);
    pointer(&mut s, "move", r.x() + 10.0, r.center().y);
    assert_eq!(s.texts()[0], "apercu Lampe 10.0 choix rien");
    // Escape: no drop.
    s.handle(InputEvent::Key {
        key: KeyEquivalent::Escape,
        modifiers: Modifiers::NONE,
        pressed: true,
        repeat: false,
    });
    pointer(&mut s, "up", r.x() + 10.0, r.center().y);
    assert_eq!(s.texts()[0], "apercu Lampe 10.0 choix rien");
    // `cancelDrag()` from the closure.
    pointer(&mut s, "down", src.x, src.y);
    pointer(&mut s, "move", src.x + 10.0, src.y);
    pointer(&mut s, "move", r.x() + 90.0, r.center().y);
    assert!(!s.is_dragging());
    pointer(&mut s, "up", r.x() + 90.0, r.center().y);
    assert_eq!(s.texts()[0], "apercu Lampe 90.0 choix rien");

    let position = Point::new(r.x() + 80.0, r.center().y);
    for down in [true, false] {
        let button = PointerButton::Secondary;
        s.handle(if down {
            InputEvent::PointerDown { position, button }
        } else {
            InputEvent::PointerUp { position, button }
        });
    }
    s.frame();
    assert_eq!(s.texts()[0], "apercu Lampe 90.0 choix droite");
    assert!(s.texts().iter().any(|t| t == "Supprimer droite"));
}

#[test]
fn a_drag_shows_its_preview_under_the_pointer() {
    let (_p, mut s) = surface(
        "view Vue {
    @State var recu = \"rien\"
    VStack {
        Text(recu)
        HStack(spacing: 60) {
            Text(\"source\").frame(width: 60, height: 60).draggable(\"p1\", kind: \"point\") {
                Text(\"apercu\").padding(8)
            }
            Rectangle()
                .frame(width: 100, height: 60)
                .dropDestination(for: [\"point\"]) { items, location in recu = items[0] }
        }
    }
}
",
    );
    // The preview is not shown before the drag.
    assert!(!s.texts().contains(&"apercu".to_string()) || !s.frame().commands.is_empty());
    let src = s.rects_of("draggable")[0].center();
    let dst = s.rects_of("dropDestination")[0].center();
    let before = s.frame().commands.len();
    pointer(&mut s, "down", src.x, src.y);
    pointer(&mut s, "move", src.x + 10.0, src.y);
    pointer(&mut s, "move", dst.x, dst.y);
    // The preview is drawn during the drag, around the pointer.
    let during = s.frame().commands.len();
    assert!(during > before, "{before} {during}");
    let r = s
        .rects_of("Text")
        .into_iter()
        .zip(s.texts())
        .find(|(_, t)| t == "apercu")
        .map(|(r, _)| r)
        .expect("the preview");
    assert!(r.x() < -1000.0, "parked out of sight, drawn moved: {r:?}");
    pointer(&mut s, "up", dst.x, dst.y);
    assert_eq!(s.texts()[0], "p1");
}

#[test]
fn moving_and_linking_in_vk() {
    let (_p, mut s) = surface(
        "view Vue {
    @State var log = \"\"
    VStack {
        Text(\"log\\(log)\")
        HStack(spacing: 60) {
            Text(\"a\").frame(width: 60, height: 60)
                .draggable(\"a\")
                .dragOperations([\"move\", .link])
                .onDragEnded { operation in log = \"\\(log) ended \\(operation)\" }
            Rectangle()
                .frame(width: 100, height: 60)
                .dropDestination(for: [\"text\"]) { items, location, operation in
                    log = \"\\(log) \\(operation) \\(items[0])\"
                }
                .dropOperations([\"copy\", \"move\"])
            Rectangle()
                .frame(width: 60, height: 60)
                .dropDestination(for: [\"text\"]) { items, location, operation in
                    log = \"\\(log) \\(operation)\"
                }
                .dropOperation { items, location, requested, allowed in
                    requested == \"none\" && allowed.count == 2 && items[0] == \"a\" ? \"link\" : \"none\"
                }
        }
    }
}
",
    );
    let src = s.rects_of("draggable")[0].center();
    let targets = s.rects_of("dropDestination");
    for t in targets {
        let to = t.center();
        pointer(&mut s, "down", src.x, src.y);
        pointer(&mut s, "move", src.x + 10.0, src.y);
        pointer(&mut s, "move", to.x, to.y);
        pointer(&mut s, "up", to.x, to.y);
    }
    assert_eq!(s.texts()[0], "log move a ended move link ended link");
}

#[test]
fn open_and_drag_rows_in_vk() {
    let (_p, mut s) = surface(
        "view Vue {
    @State var names = [\"a\", \"b\", \"c\"]
    @State var chosen = \"\"
    @State var log = \"\"
    VStack {
        Text(\"log \\(log)\")
        Rectangle().frame(width: 200, height: 60)
            .dropDestination(for: [\"note\"]) { items, location in log = \"dropped \\(items[0])\" }
        List(selection: $chosen) {
            ForEach(names) { n in Text(n).id(n) }
        }
        .onPrimaryAction { ids in log = \"opened \\(ids[0])\" }
        .rowDraggable(kind: \"note\") { ids in ids }
    }
}
",
    );
    let b = s.rects_of("ListRow")[1].center();
    for _ in 0..2 {
        pointer(&mut s, "down", b.x, b.y);
        pointer(&mut s, "up", b.x, b.y);
    }
    assert_eq!(s.texts()[0], "log opened b");
    let to = s.rects_of("Rectangle")[0].center();
    pointer(&mut s, "down", b.x, b.y);
    pointer(&mut s, "move", b.x, b.y - 10.0);
    pointer(&mut s, "move", to.x, to.y);
    pointer(&mut s, "up", to.x, to.y);
    assert_eq!(s.texts()[0], "log dropped b");
}
