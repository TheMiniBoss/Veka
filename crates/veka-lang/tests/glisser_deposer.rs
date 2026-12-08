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
