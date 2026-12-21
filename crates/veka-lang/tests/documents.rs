//! `documentGroup` and `$object.field` in `.vk`.

use veka_lang::{Program, Val};
use veka_ui::prelude::*;

const SRC: &str = r#"@Observable class Note {
    var text = "Hello"
}

@Observable class Board {
    var title = "Plan"
    var count = 2
}

view NoteEditor {
    @Environment(Note.self) var note
    VStack {
        Text(note.text)
        TextField("Text", text: $note.text)
    }
}

documentGroup Note(types: ["note", "txt"], name: "Note", width: 500) {
    NoteEditor()
}
"#;

fn ok(src: &str) -> Program {
    let p = Program::new(src);
    let e: Vec<String> = p.errors().iter().map(ToString::to_string).collect();
    assert!(e.is_empty(), "{e:?}");
    p
}

#[test]
fn a_document_group_shows_its_object() {
    let p = ok(SRC);
    assert_eq!(p.document_groups(), vec!["Note".to_string()]);
    let obj = p.object_from_bytes("Note", b"From the file").unwrap();
    let mut s = Surface::new(p.document_view(&obj));
    s.resize(Size::new(500.0, 300.0), 1.0);
    s.frame();
    assert!(s.texts().contains(&"From the file".to_owned()), "{:?}", s.texts());
    obj.set("text", Val::Str("Changed".into())).unwrap();
    s.frame();
    assert!(s.texts().contains(&"Changed".to_owned()), "{:?}", s.texts());
    assert_eq!(p.object_to_bytes(&obj).unwrap(), b"Changed");
    // `$note.text`: the field writes the object.
    let at = s.rects_of("TextField")[0].center();
    let button = veka_ui::PointerButton::Primary;
    s.handle(veka_ui::InputEvent::PointerDown { position: at, button });
    s.handle(veka_ui::InputEvent::PointerUp { position: at, button });
    s.handle(veka_ui::InputEvent::Char('!'));
    s.frame();
    let text = obj.fields_untracked()[0].1.clone();
    assert!(matches!(&text, Val::Str(t) if t.contains('!')), "{text:?}");
}

#[test]
fn several_fields_are_saved_as_json() {
    let p = ok(SRC);
    let obj = p.new_object("Board").unwrap();
    let bytes = p.object_to_bytes(&obj).unwrap();
    let text = String::from_utf8(bytes.clone()).unwrap();
    assert!(text.contains("\"title\": \"Plan\""), "{text}");
    let again = p.object_from_bytes("Board", br#"{"count": 5}"#).unwrap();
    assert_eq!(again.get("count"), Some(Val::Int(5)));
    assert_eq!(again.get("title"), Some(Val::Str("Plan".into())));
    assert!(p.object_from_bytes("Board", b"not json").is_err());
}

#[test]
fn the_printer_keeps_the_document_group() {
    let (m, e) = veka_lang::parse(SRC);
    assert!(e.is_empty(), "{e:?}");
    let text = veka_lang::print(&m);
    assert!(
        text.contains("documentGroup Note(types: [\"note\", \"txt\"]"),
        "{text}"
    );
    assert!(text.contains("$note.text"), "{text}");
    assert_eq!(veka_lang::print(&veka_lang::parse(&text).0), text);
}

/// The `.vk` example of the site's guide, read from the page itself.
#[test]
fn the_example_of_the_guide() {
    let page = include_str!("../../../site/content/fr/docs/guides/documents.md").replace("\r\n", "\n");
    let start = page.find("```vk tab\n").expect("a .vk example") + "```vk tab\n".len();
    let src = &page[start..start + page[start..].find("```").unwrap()];
    let p = ok(src);
    assert_eq!(p.document_groups(), vec!["Note".to_string()]);
    let obj = p.object_from_bytes("Note", b"Courses").unwrap();
    let mut s = Surface::new(p.document_view(&obj));
    s.resize(Size::new(500.0, 300.0), 1.0);
    s.frame();
    // The editor shows the note (as screen readers read it).
    let nodes = s.accessibility_update().nodes;
    assert!(
        nodes.iter().any(|(_, n)| n.value() == Some("Courses")),
        "{nodes:?}"
    );
}
