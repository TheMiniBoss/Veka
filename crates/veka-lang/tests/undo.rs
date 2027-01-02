//! Undo and Redo in `.vk`: `@Environment(\.undoManager)`, `withUndo`, `undo.register`, `undo.group`.

use veka_lang::Program;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn ok(src: &str) -> Program {
    let p = Program::new(src);
    let e: Vec<String> = p.errors().iter().map(ToString::to_string).collect();
    assert!(e.is_empty(), "{e:?}");
    p
}

fn surface(p: &Program, view: &str) -> Surface {
    let mut s = Surface::new(p.view(view));
    s.resize(Size::new(500.0, 400.0), 1.0);
    s.frame();
    s
}

fn click_text(s: &mut Surface, t: &str) {
    let texts = s.texts();
    let i = texts
        .iter()
        .position(|x| x == t)
        .unwrap_or_else(|| panic!("{t} in {texts:?}"));
    let p = s.rects_of("Text")[i].center();
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerDown { position: p, button });
    s.handle(InputEvent::PointerUp { position: p, button });
    s.frame();
}

fn undo_key(s: &mut Surface, redo: bool) {
    let mut modifiers = Modifiers::COMMAND;
    if redo {
        modifiers |= Modifiers::SHIFT;
    }
    s.handle(InputEvent::Key {
        key: KeyEquivalent::Character('z'),
        modifiers,
        pressed: true,
        repeat: false,
    });
    s.frame();
}

fn has(s: &Surface, t: &str) -> bool {
    s.texts().iter().any(|x| x == t)
}

#[test]
fn with_undo_in_vk() {
    let p = ok(r#"
@Observable class Doc {
    var title = "Draft"
}

view Editor {
    @State var count = 0
    @State var doc = Doc()
    @Environment(\.undoManager) var undo
    VStack {
        Text("Count \(count)")
        Text("Title \(doc.title)")
        Button("Add") { withUndo("Add") { count += 1 } }
        Button("Rename") {
            withUndo("Rename") {
                doc.title = "Final"
                count = 10
            }
        }
        Text(undo.undoMenuItemTitle)
        Text("can redo \(undo.canRedo)")
    }
}
"#);
    let mut s = surface(&p, "Editor");
    assert!(has(&s, "Undo"), "{:?}", s.texts());
    click_text(&mut s, "Add");
    click_text(&mut s, "Rename");
    assert!(has(&s, "Count 10") && has(&s, "Title Final"), "{:?}", s.texts());
    assert!(has(&s, "Undo Rename"), "{:?}", s.texts());
    undo_key(&mut s, false);
    assert!(has(&s, "Count 1") && has(&s, "Title Draft"), "{:?}", s.texts());
    assert!(has(&s, "can redo true"), "{:?}", s.texts());
    undo_key(&mut s, false);
    assert!(has(&s, "Count 0"), "{:?}", s.texts());
    undo_key(&mut s, true);
    undo_key(&mut s, true);
    assert!(has(&s, "Count 10") && has(&s, "Title Final"), "{:?}", s.texts());
}

#[test]
fn register_and_group_in_vk() {
    let p = ok(r#"
view Editor {
    @State var count = 0
    @Environment(\.undoManager) var undo
    VStack {
        Text("Count \(count)")
        Button("Add two") {
            undo.group("Add two") {
                let old = count
                count += 2
                undo.register("") { count = old }
            }
        }
        Button("Undo") { undo.undo() }
        Text("\(undo.undoActionName)|")
    }
}
"#);
    let mut s = surface(&p, "Editor");
    click_text(&mut s, "Add two");
    assert!(has(&s, "Count 2"), "{:?}", s.texts());
    assert!(has(&s, "Add two|"), "{:?}", s.texts());
    click_text(&mut s, "Undo");
    assert!(has(&s, "Count 0"), "{:?}", s.texts());
}

#[test]
fn wrong_undo_uses_are_errors() {
    let p = Program::new(
        r#"
view V {
    @Environment(\.undoManagr) var undo
    Text("x")
}
"#,
    );
    let mut s = surface(&p, "V");
    s.frame();
    assert!(
        s.texts().iter().any(|t| t.contains("undoManagr")),
        "{:?}",
        s.texts()
    );
}

#[test]
fn the_printer_keeps_the_key_path() {
    let src = "view V {\n    @Environment(\\.undoManager) var undo\n\n    Text(\"x\")\n}\n";
    let printed = veka_lang::print(&veka_lang::parse(src).0);
    assert!(
        printed.contains(r"@Environment(\.undoManager) var undo"),
        "{printed}"
    );
}

/// The `.vk` example of the site's guide, read from the page itself.
#[test]
fn the_example_of_the_guide() {
    let page = include_str!("../../../site/content/fr/docs/guides/undo.md").replace("\r\n", "\n");
    let start = page.find("```vk tab\n").expect("a .vk example") + "```vk tab\n".len();
    let src = &page[start..start + page[start..].find("```").unwrap()];
    let p = ok(src);
    let mut s = surface(&p, "Score");
    click_text(&mut s, "Ajouter 10");
    click_text(&mut s, "Ajouter 10");
    assert!(has(&s, "20 points"), "{:?}", s.texts());
    click_text(&mut s, "Undo Add");
    assert!(has(&s, "10 points"), "{:?}", s.texts());
}
