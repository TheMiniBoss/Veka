//! `.alert` and `.confirmationDialog` in `.vk`.

use veka_lang::Program;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(src: &str) -> Surface {
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(600.0, 500.0), 1.0);
    s.frame();
    s
}

fn settle(s: &mut Surface) {
    for _ in 0..40 {
        s.frame();
    }
}

fn click_text(s: &mut Surface, t: &str) {
    let texts = s.texts();
    let i = texts
        .iter()
        .position(|x| x == t)
        .unwrap_or_else(|| panic!("{t} in {texts:?}"));
    let p = s.rects_of("Text")[i].center();
    s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position: p,
        button: PointerButton::Primary,
    });
    settle(s);
}

fn press(s: &mut Surface, key: KeyEquivalent) {
    for pressed in [true, false] {
        s.handle(InputEvent::Key {
            key,
            modifiers: Modifiers::NONE,
            pressed,
            repeat: false,
        });
    }
    settle(s);
}

const SRC: &str = r#"view Vue {
    @State var asking = false
    @State var files = 3

    VStack {
        Text("\(files) files")
        Button("Delete one") { asking = true }
            .alert("Delete the file?", isPresented: $asking, message: "You cannot undo this.") {
                Button("Delete", role: .destructive) { files -= 1 }
                Button("Cancel", role: .cancel) {}
            }
    }
}"#;

#[test]
fn une_alerte_en_vk() {
    let mut s = surface(SRC);
    click_text(&mut s, "Delete one");
    assert!(s.texts().contains(&"You cannot undo this.".to_owned()));
    click_text(&mut s, "Delete");
    assert!(s.texts().contains(&"2 files".to_owned()), "{:?}", s.texts());
    // Escape: the cancel button, nothing deleted.
    click_text(&mut s, "Delete one");
    press(&mut s, KeyEquivalent::Escape);
    assert!(s.texts().contains(&"2 files".to_owned()));
    assert_eq!(s.rects_of("Sheet")[0].width(), 0.0);
}

#[test]
fn un_dialogue_de_confirmation_en_vk() {
    let mut s = surface(
        r#"view Vue {
            @State var asking = true
            @State var choice = "none"

            Text(choice)
                .confirmationDialog("Export", isPresented: $asking, titleVisibility: .hidden) {
                    Button("Cancel", role: .cancel) {}
                    Button("PNG") { choice = "png" }
                    Button("PDF") { choice = "pdf" }
                }
        }"#,
    );
    let t = s.texts();
    assert!(!t.contains(&"Export".to_owned()));
    // Enter: the first button without a role.
    press(&mut s, KeyEquivalent::Enter);
    assert!(s.texts().contains(&"png".to_owned()), "{:?}", s.texts());
}

/// The `.vk` example of the site's guide, read from the page itself.
#[test]
fn l_exemple_du_guide() {
    let page = include_str!("../../../site/content/fr/docs/guides/alerts.md").replace("\r\n", "\n");
    let start = page.find("```vk tab\n").expect("a .vk example") + "```vk tab\n".len();
    let src = &page[start..start + page[start..].find("```").unwrap()];
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Corbeille"));
    s.resize(Size::new(600.0, 500.0), 1.0);
    s.frame();
    click_text(&mut s, "Vider la corbeille…");
    let t = s.texts();
    for w in [
        "Vider la corbeille ?",
        "Cette action est définitive.",
        "Vider",
        "Annuler",
    ] {
        assert!(t.contains(&w.to_owned()), "{w} in {t:?}");
    }
    click_text(&mut s, "Vider");
    let t = s.texts();
    assert!(t.contains(&"0 fichiers".to_owned()), "{t:?}");
    assert!(t.contains(&"Corbeille vidée".to_owned()), "{t:?}");
    press(&mut s, KeyEquivalent::Enter);
    assert!(s.rects_of("Sheet").iter().all(|r| r.width() == 0.0));
}

#[test]
fn composants_semantiques_en_vk() {
    let mut s = surface(
        r#"view Vue {
            @State var details = false
            @State var saved = 0

            VStack {
                ContentUnavailableView(title: "No Notes", systemImage: "note.text", description: "Notes appear here.") {
                    Button("New Note") { details = true }
                }
                ActionRow {
                    Button("Save", role: .primary) { saved += 1 }
                    Button("Cancel", role: .cancel) {}
                }
            }
            .inspector(isPresented: $details) {
                Text("Inspector")
            }
        }"#,
    );
    let at = |s: &Surface, t: &str| {
        let i = s
            .texts()
            .iter()
            .position(|x| x == t)
            .unwrap_or_else(|| panic!("{t}"));
        s.rects_of("Text")[i].center()
    };
    assert!(s.texts().contains(&"Notes appear here.".to_owned()));
    assert!(at(&s, "Cancel").x < at(&s, "Save").x);
    click_text(&mut s, "New Note");
    assert!(s.texts().contains(&"Inspector".to_owned()), "{:?}", s.texts());
}

#[test]
fn a_closed_sheet_or_alert_lets_escape_reach_a_shortcut() {
    for presentation in [
        ".sheet(isPresented: $shown) { Text(\"s\") }",
        ".alert(\"Title\", isPresented: $shown) { Button(\"OK\") { } }",
    ] {
        let mut s = surface(&format!(
            "view Vue {{
    @State var n = 0
    @State var shown = false
    VStack {{
        Text(\"n \\(n)\")
        Button(\"Up\") {{ n += 1 }}.keyboardShortcut(.escape, modifiers: [])
    }}
    {presentation}
}}"
        ));
        press(&mut s, KeyEquivalent::Escape);
        assert!(
            s.texts().contains(&"n 1".to_string()),
            "{presentation}: {:?}",
            s.texts()
        );
    }
}

#[test]
fn an_open_sheet_still_closes_with_escape() {
    let mut s = surface(
        "view Vue {
    @State var shown = true
    VStack {
        Text(shown ? \"open\" : \"closed\")
    }
    .sheet(isPresented: $shown) { Text(\"s\") }
}",
    );
    settle(&mut s);
    press(&mut s, KeyEquivalent::Escape);
    assert!(s.texts().contains(&"closed".to_string()), "{:?}", s.texts());
}
