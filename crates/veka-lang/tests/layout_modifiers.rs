//! The small layout modifiers in `.vk`, written as in SwiftUI: `.overlay`, `.background { }`, `.mask`,
//! `.fixedSize`, `.layoutPriority`, `.position`, `.zIndex` and `.frame(alignment:)`.

use veka_lang::Program;
use veka_ui::prelude::*;

fn surface(view: Element, w: f32, h: f32) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(w, h), 1.0);
    s.frame();
    s
}

fn ok(src: &str) -> Program {
    let p = Program::new(src);
    let e: Vec<String> = p.errors().iter().map(ToString::to_string).collect();
    assert!(e.is_empty(), "{e:?}");
    p
}

const SRC: &str = r#"
view Layout {
    VStack(spacing: 0) {
        Rectangle()
            .frame(width: 100, height: 50)
            .overlay(alignment: .topTrailing) {
                Circle().frame(width: 10, height: 10)
            }
        Text("Hello")
            .padding(10)
            .background(alignment: .center) {
                RoundedRectangle(4).fill(.blue)
            }
        Text("Plain").background(.red)
        Rectangle().frame(width: 40, height: 40).mask { Circle() }
        Text("A sentence long enough to wrap").fixedSize().frame(width: 60)
        HStack {
            Text("first label that is long")
            Text("second label that is long").layoutPriority(1)
        }
        .frame(width: 260)
        ZStack {
            Ellipse().frame(width: 20, height: 20).position(x: 50, y: 30).zIndex(1)
        }
        .frame(width: 200, height: 100)
        Capsule().frame(width: 10, height: 10).frame(width: 100, height: 100, alignment: .bottomTrailing)
        Spacer()
    }
}
"#;

#[test]
fn the_layout_modifiers_in_vk() {
    let p = ok(SRC);
    let s = surface(p.view("Layout"), 400.0, 800.0);
    let o = s.rects_of("overlay")[0];
    let c = s.rects_of("Circle")[0];
    assert!(
        (c.max_x() - o.max_x()).abs() < 0.5 && (c.y() - o.y()).abs() < 0.5,
        "{c:?} / {o:?}"
    );
    assert_eq!(s.rects_of("background").len(), 2);
    assert_eq!(s.rects_of("mask").len(), 1);
    assert!(s.rects_of("fixedSize")[0].width() > 100.0);
    assert_eq!(s.rects_of("layoutPriority").len(), 1);
    let z = s.rects_of("ZStack")[0];
    let e = s.rects_of("Ellipse")[0];
    assert!(
        (e.x() - (z.x() + 40.0)).abs() < 0.5 && (e.y() - (z.y() + 20.0)).abs() < 0.5,
        "{e:?} / {z:?}"
    );
    let f = s.rects_of("frame");
    let cap = s.rects_of("Capsule")[0];
    let outer = f
        .iter()
        .find(|r| (r.width() - 100.0).abs() < 0.5 && (r.height() - 100.0).abs() < 0.5)
        .unwrap();
    assert!(
        (cap.max_x() - outer.max_x()).abs() < 0.5 && (cap.max_y() - outer.max_y()).abs() < 0.5,
        "{cap:?}"
    );
}

/// The example of the site's guide (`docs/guides/layout-modifiers.md`).
const GUIDE: &str = r#"
view Entete {
    HStack(spacing: 16) {
        Button("Boîte") { }
            .overlay(alignment: .topTrailing) {
                Text("3")
                    .font(.caption)
                    .foregroundStyle(.white)
                    .padding(horizontal: 6, vertical: 2)
                    .background(.red, shape: .capsule)
            }
        Rectangle().fill(.Blue).frame(width: 48, height: 48).mask { Circle() }
        Text("Un titre qui garde sa ligne").fixedSize()
    }
    .padding(16)
}
"#;

#[test]
fn the_example_of_the_guide() {
    let p = ok(GUIDE);
    let s = surface(p.view("Entete"), 600.0, 200.0);
    assert_eq!(s.rects_of("overlay").len(), 1);
    assert_eq!(s.rects_of("mask").len(), 1);
    assert_eq!(s.rects_of("fixedSize").len(), 1);
}
