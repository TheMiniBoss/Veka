//! `.onSourceDrop` on a `VkPreview`: dropping a view on the declarations of the previewed file.

use veka_lang::Program;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

const HUB: &str = r#"
view Hub {
    @State var code = "view P {\n    @State var n = 0\n    VStack {\n        Text(\"a\")\n        Text(\"b\")\n        HStack {\n            Text(\"c\")\n            Text(\"d\")\n        }\n        HStack { }.frame(width: 80, height: 30)\n        Text(\"taken \\(n)\").dropDestination(for: [\"veka.view\"]) { items, location in\n            n += 1\n        }\n    }\n}\n"
    @State var got = "none"
    VStack {
        Text("drag").draggable("Button", kind: "veka.view")
        VkPreview(source: code, view: "P")
            .onSourceDrop(for: ["veka.view"]) { items, place in
                got = "\(items[0]) \(place.line):\(place.column) \(place.edge) \(place.chain.count)"
            }
        Text(got)
    }
}
"#;

fn surface() -> Surface {
    let p = Program::new(HUB);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Hub"));
    s.resize(Size::new(500.0, 500.0), 1.0);
    s.frame();
    s
}

fn text_rect(s: &Surface, t: &str) -> Rect {
    s.rects_of("Text")
        .into_iter()
        .zip(s.texts())
        .find(|(_, x)| x == t)
        .map(|(r, _)| r)
        .unwrap_or_else(|| panic!("{t} in {:?}", s.texts()))
}

fn pointer(s: &mut Surface, kind: &str, p: Point) {
    let button = PointerButton::Primary;
    s.handle(match kind {
        "down" => InputEvent::PointerDown { position: p, button },
        "up" => InputEvent::PointerUp { position: p, button },
        _ => InputEvent::PointerMoved { position: p },
    });
    s.frame();
}

/// Drags "drag" to `to`, checks the outline while over it, and drops.
fn drop_at(s: &mut Surface, to: Point) -> String {
    let from = text_rect(s, "drag").center();
    pointer(s, "down", from);
    pointer(s, "move", Point::new(from.x + 10.0, from.y + 10.0));
    pointer(s, "move", to);
    pointer(s, "up", to);
    s.texts().last().cloned().unwrap_or_default()
}

#[test]
fn a_drop_names_the_declaration_and_the_edge() {
    let mut s = surface();
    // The top half of a view in a VStack: before it. Its chain: it, then the VStack (the view `P` itself is not a declaration that can be picked).
    let a = text_rect(&s, "a");
    assert_eq!(
        drop_at(&mut s, Point::new(a.center().x, a.y() + 1.0)),
        "Button 4:9 before 2"
    );
    // The bottom half: after it.
    let b = text_rect(&s, "b");
    assert_eq!(
        drop_at(&mut s, Point::new(b.center().x, b.max_y() - 1.0)),
        "Button 5:9 after 2"
    );
    // In an HStack, the halves are left and right.
    let c = text_rect(&s, "c");
    assert_eq!(
        drop_at(&mut s, Point::new(c.x() + 1.0, c.center().y)),
        "Button 7:13 before 3"
    );
    let d = text_rect(&s, "d");
    assert_eq!(
        drop_at(&mut s, Point::new(d.max_x() - 1.0, d.center().y)),
        "Button 8:13 after 3"
    );
}

#[test]
fn a_drop_on_an_empty_container_goes_inside() {
    let mut s = surface();
    let c = text_rect(&s, "c");
    let taken = text_rect(&s, "taken 0");
    // The empty HStack sits between the HStack of "c" and the text "taken 0".
    let at = Point::new(taken.center().x, (c.max_y() + taken.y()) / 2.0);
    assert_eq!(drop_at(&mut s, at), "Button 10:9 inside 2");
}

#[test]
fn the_previewed_app_never_sees_the_drop() {
    let mut s = surface();
    let taken = text_rect(&s, "taken 0");
    assert_eq!(drop_at(&mut s, taken.center()), "Button 11:9 after 2");
    assert!(s.texts().contains(&"taken 0".to_string()), "{:?}", s.texts());
}

/// The outline of `r` and the insertion line along its top edge, in what the surface draws.
fn marks(s: &Surface, r: Rect) -> (bool, bool) {
    let mut outline = false;
    let mut line = false;
    for c in &s.draw_list().commands {
        match c {
            veka_graphics::DrawCommand::StrokeShape { rect, .. } => {
                outline |= *rect == r.inset(veka_foundation::Insets::all(-1.0));
            }
            veka_graphics::DrawCommand::FillShape { rect, .. } => {
                line |= rect.width() == r.width() && rect.height() == 3.0 && rect.max_y() <= r.y();
            }
            _ => {}
        }
    }
    (outline, line)
}

#[test]
fn the_target_is_outlined_while_dragging_and_not_after() {
    let mut s = surface();
    let from = text_rect(&s, "drag").center();
    let a = text_rect(&s, "a");
    let to = Point::new(a.center().x, a.y() + 1.0);
    pointer(&mut s, "down", from);
    pointer(&mut s, "move", Point::new(from.x + 10.0, from.y + 10.0));
    pointer(&mut s, "move", to);
    assert_eq!(marks(&s, a), (true, true));
    pointer(&mut s, "up", to);
    assert_eq!(marks(&s, a), (false, false));
}
