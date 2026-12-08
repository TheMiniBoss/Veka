//! Gestures in `.vk`.

use veka_lang::Program;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(src: &str) -> (Program, Surface) {
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(300.0, 300.0), 1.0);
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
fn glisser_survoler_et_cliquer_en_vk() {
    let (_p, mut s) = surface(
        "view Vue {
    @State var dx = 0.0
    @State var fin = 0.0
    @State var survol = false
    @State var clics = 0
    VStack {
        Text(\"dx \\(Int(dx)) fin \\(Int(fin)) survol \\(survol) clics \\(clics)\")
        Rectangle()
            .frame(width: 100, height: 100)
            .gesture(DragGesture(minimumDistance: 0)
                .onChanged { v in dx = v.translation.width }
                .onEnded { v in fin = v.location.x })
            .onHover { inside in survol = inside }
        Circle()
            .frame(width: 40, height: 40)
            .onTapGesture(count: 2) { clics += 1 }
    }
}
",
    );
    let r = s.rects_of("gesture")[0];
    let (x, y) = (r.x() + 10.0, r.y() + 10.0);
    pointer(&mut s, "move", x, y);
    pointer(&mut s, "down", x, y);
    pointer(&mut s, "move", x + 30.0, y);
    pointer(&mut s, "up", x + 40.0, y);
    assert!(
        s.texts()[0].starts_with("dx 40 fin 50 survol true"),
        "{:?}",
        s.texts()
    );
    let c = s.rects_of("Circle")[0].center();
    for _ in 0..2 {
        pointer(&mut s, "down", c.x, c.y);
        pointer(&mut s, "up", c.x, c.y);
    }
    assert!(s.texts()[0].ends_with("survol false clics 1"), "{:?}", s.texts());
}

#[test]
fn la_molette_la_geometrie_et_la_zone_de_clic_en_vk() {
    let (_p, mut s) = surface(
        "view Vue {
    @State var zoom = 1.0
    @State var largeur = 0.0
    VStack {
        Text(\"zoom \\(zoom) largeur \\(largeur)\")
        Rectangle()
            .frame(width: 120, height: 80)
            .onScrollWheel { w in zoom = zoom + w.delta.y / 10 }
            .onGeometryChange { r in largeur = r.width }
            .contentShape(.rectangle)
            .allowsHitTesting(true)
    }
}
",
    );
    s.frame();
    let c = s.rects_of("onScrollWheel")[0].center();
    s.handle(InputEvent::Scroll {
        position: c,
        delta: Vector::new(0.0, 10.0),
        phase: veka_foundation::ScrollPhase::Wheel,
    });
    s.frame();
    assert_eq!(s.texts()[0], "zoom 2.0 largeur 120.0");
}

#[test]
fn un_geste_inconnu_est_signale() {
    let p = Program::new(
        "view Vue {
    Rectangle()
        .gesture(SpatialTapGesture().onChanged { v in })
}
",
    );
    assert!(p.errors().is_empty());
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(100.0, 100.0), 1.0);
    s.frame();
    assert!(
        s.texts()[0].contains("n'a pas de `.onChanged`"),
        "{:?}",
        s.texts()
    );
}
