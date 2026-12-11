//! `ViewThatFits`, `OverflowStack` and `.overflowPriority` in `.vk`.

use veka_lang::Program;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(view: Element, w: f32, h: f32) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(w, h), 1.0);
    s.frame();
    s
}

fn click(s: &mut Surface, p: Point) {
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerMoved { position: p });
    s.handle(InputEvent::PointerDown { position: p, button });
    s.handle(InputEvent::PointerUp { position: p, button });
    s.frame();
}

fn ok(src: &str) -> Program {
    let p = Program::new(src);
    let e: Vec<String> = p.errors().iter().map(ToString::to_string).collect();
    assert!(e.is_empty(), "{e:?}");
    p
}

const SRC: &str = r#"
view Row {
    @State var last = "none"

    VStack {
        OverflowStack(spacing: 6) {
            Button("Cut") { last = "cut" }
            Button("Copy") { last = "copy" }
            Button("Paste") { last = "paste" }
                .overflowPriority(.never)
            Button("Delete") { last = "delete" }
            Button("Rename") { last = "rename" }
                .overflowPriority(-1)
        }
        ViewThatFits(in: .horizontal) {
            Text("A long label for the wide variant")
            Text("Short")
        }
        Text(last)
    }
}
"#;

#[test]
fn overflow_stack_in_vk_folds_into_a_menu() {
    let p = ok(SRC);
    let mut s = surface(p.view("Row"), 210.0, 300.0);
    let b = s.rects_of("Button");
    assert_eq!(b.len(), 5);
    assert_eq!(b[4].width(), 0.0, "Rename (-1) goes first: {b:?}");
    assert!(b[2].width() > 0.0, "Paste (.never) stays");
    let more = s
        .rects_of("Picker")
        .into_iter()
        .find(|r| r.width() > 0.0)
        .expect("« … »");
    click(&mut s, more.center());
    let lines = s.rects_of("MenuItem");
    assert!(!lines.is_empty());
    click(&mut s, lines.last().unwrap().center());
    assert!(s.texts().contains(&"rename".to_string()), "{:?}", s.texts());
    // ViewThatFits: the short variant.
    let t: Vec<(String, Rect)> = s.texts().into_iter().zip(s.rects_of("Text")).collect();
    let long = t.iter().find(|(x, _)| x.starts_with("A long")).unwrap().1;
    assert_eq!(long.width(), 0.0);
}

#[test]
fn wide_enough_nothing_folds() {
    let p = ok(SRC);
    let s = surface(p.view("Row"), 900.0, 300.0);
    assert!(s.rects_of("Button").iter().all(|r| r.width() > 0.0));
    assert!(s.rects_of("Picker").iter().all(|r| r.width() == 0.0) || s.rects_of("Picker").is_empty());
}

#[test]
fn a_folded_toggle_in_vk_shows_and_changes_its_state() {
    let p = ok(r#"
view T {
    @State var grid = true

    VStack {
        OverflowStack {
            Text("A long title that takes the room")
            Toggle("Grid", isOn: $grid)
        }
        Text(grid ? "on" : "off")
    }
}
"#);
    let mut s = surface(p.view("T"), 240.0, 300.0);
    assert!(s.texts().contains(&"on".to_string()));
    let more = s
        .rects_of("Picker")
        .into_iter()
        .find(|r| r.width() > 0.0)
        .expect("« … »");
    click(&mut s, more.center());
    assert_eq!(s.rects_of("Checkmark").len(), 1, "checked");
    let line = s.rects_of("MenuItem")[0];
    click(&mut s, line.center());
    assert!(s.texts().contains(&"off".to_string()), "{:?}", s.texts());
    click(&mut s, more.center());
    assert!(s.rects_of("Checkmark").is_empty(), "unchecked");
    assert_eq!(s.rects_of("CheckmarkOff").len(), 1);
}
