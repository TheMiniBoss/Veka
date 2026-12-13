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
