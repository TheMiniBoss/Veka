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
    assert!(s.texts()[0].contains("has no `.onChanged`"), "{:?}", s.texts());
}

#[test]
fn a_long_press_a_turn_and_the_default_focus_in_vk() {
    let (_p, mut s) = surface(
        "view Vue {
    @State var held = false
    @State var long = 0
    @State var turn = 0.0
    @State var focus = \"\"
    VStack {
        Text(\"held \\(held) long \\(long) turn \\(Int(turn)) focus \\(focus)\")
        Rectangle()
            .frame(width: 60, height: 60)
            .gesture(LongPressGesture(minimumDuration: 0.2)
                .onChanged { h in held = h }
                .onEnded { v in long += 1 })
            .gesture(RotateGesture().onChanged { v in turn = v.rotation })
        Circle()
            .frame(width: 40, height: 40)
            .onLongPressGesture(minimumDuration: 0) {
                long += 10
                announce(\"Held\", priority: .high)
            }
        HStack {
            Rectangle().focusable().focused($focus, equals: \"a\")
            Rectangle().focusable().focused($focus, equals: \"b\")
        }
        .focusSection()
        .focusScope()
        .defaultFocus($focus, \"b\")
    }
}
",
    );
    s.frame();
    assert_eq!(s.texts()[0], "held false long 0 turn 0 focus b");
    let now = |s: &mut Surface, t: u64| {
        s.frame_at(veka_foundation::Instant::from_nanos(t * 1_000_000));
        s.frame();
    };
    let r = s.rects_of("gesture")[0];
    now(&mut s, 1000);
    pointer(&mut s, "down", r.x() + 5.0, r.y() + 5.0);
    now(&mut s, 1100);
    assert!(s.texts()[0].starts_with("held true long 0"), "{:?}", s.texts());
    now(&mut s, 1300);
    assert!(s.texts()[0].starts_with("held false long 1"), "{:?}", s.texts());
    pointer(&mut s, "up", r.x() + 5.0, r.y() + 5.0);
    for (delta, phase) in [(0.0, ScrollPhase::Began), (45.0, ScrollPhase::Changed)] {
        s.handle(InputEvent::Rotate {
            position: r.center(),
            delta,
            phase,
        });
    }
    s.frame();
    assert!(s.texts()[0].contains("turn 45"), "{:?}", s.texts());
    let c = *s.rects_of("gesture").last().unwrap();
    pointer(&mut s, "down", c.center().x, c.center().y);
    now(&mut s, 1400);
    assert!(s.texts()[0].contains("long 11"), "{:?}", s.texts());
}
