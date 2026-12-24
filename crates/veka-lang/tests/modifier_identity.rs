//! A modifier whose value turns it off keeps the views inside as they are: what they hold stays when the
//! value changes.

use veka_lang::Program;
use veka_ui::prelude::*;

fn click(s: &mut Surface, i: usize) {
    let position = s.rects_of("Button")[i].center();
    s.handle(veka_ui::InputEvent::PointerDown {
        position,
        button: veka_ui::PointerButton::Primary,
    });
    s.handle(veka_ui::InputEvent::PointerUp {
        position,
        button: veka_ui::PointerButton::Primary,
    });
    s.frame();
}

fn surface(src: &str) -> Surface {
    let p = Program::new(src);
    let e: Vec<String> = p.errors().iter().map(ToString::to_string).collect();
    assert!(e.is_empty(), "{e:?}");
    let mut s = Surface::new(p.view("App"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    s
}

#[test]
fn turning_a_modifier_on_keeps_the_state_of_the_views_inside() {
    for modifier in [
        r#".colorScheme(on ? .dark : .system)"#,
        r#".underline(isActive: on)"#,
        r#".strikethrough(isActive: on)"#,
        r#".scrollClipDisabled(on)"#,
        r#".keyboardShortcut(on ? "k" : "")"#,
    ] {
        let mut s = surface(&format!(
            r#"view App {{
    @State var on = false
    VStack {{
        Button("Go") {{ on = !on }}
        Counter()
            {modifier}
    }}
}}
view Counter {{
    @State var count = 0
    Button("\(count)") {{ count += 1 }}
}}
"#
        ));
        click(&mut s, 1);
        // On, then off again.
        for _ in 0..2 {
            click(&mut s, 0);
            assert_eq!(s.texts(), vec!["Go", "1"], "{modifier}");
        }
    }
}

#[test]
fn an_empty_shortcut_shows_nothing_in_a_menu() {
    let mut s = surface(
        r#"view App {
    Menu("More") {
        Button("Open") { }
            .keyboardShortcut("")
    }
}
"#,
    );
    let button = s.rects_of("Picker")[0].center();
    s.handle(veka_ui::InputEvent::PointerDown {
        position: button,
        button: veka_ui::PointerButton::Primary,
    });
    s.handle(veka_ui::InputEvent::PointerUp {
        position: button,
        button: veka_ui::PointerButton::Primary,
    });
    s.frame();
    let texts = s.texts();
    assert!(texts.iter().any(|t| t == "Open"), "{texts:?}");
    assert!(!texts.iter().any(|t| t.contains("F0")), "{texts:?}");
}
