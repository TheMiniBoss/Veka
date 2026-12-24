//! A view keeps its state when the views written before it come and go.

use veka_lang::Program;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

/// A button that counts its clicks.
const COUNTER: &str = r#"
view Counter {
    @Param var name: String = "n"
    @State var n = 0
    Button("\(name) \(n)") { n += 1 }
}
"#;

fn show(src: &str) -> Surface {
    let p = Program::new(&format!("{COUNTER}{src}"));
    let errors: Vec<String> = p.errors().iter().map(ToString::to_string).collect();
    assert!(errors.is_empty(), "{errors:?}");
    let mut s = Surface::new(p.view("Hub"));
    s.resize(Size::new(600.0, 600.0), 1.0);
    settle(&mut s);
    s
}

fn settle(s: &mut Surface) {
    for _ in 0..3 {
        s.frame();
    }
}

fn click(s: &mut Surface, text: &str) {
    let texts = s.texts();
    let at = texts
        .iter()
        .position(|t| t == text)
        .unwrap_or_else(|| panic!("{text} in {texts:?}"));
    let position = s.rects_of("Text")[at].center();
    s.handle(InputEvent::PointerDown {
        position,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position,
        button: PointerButton::Primary,
    });
    settle(s);
}

fn has(s: &Surface, text: &str) -> bool {
    s.texts().iter().any(|t| t == text)
}

/// Counts once, switches the condition on then off, and checks the count after each switch.
fn keeps_its_state(src: &str) {
    let mut s = show(src);
    click(&mut s, "n 0");
    for round in ["on", "off"] {
        click(&mut s, "Switch");
        assert!(has(&s, "n 1"), "{round}: {:?}", s.texts());
        let banner = s.texts().iter().any(|t| t.starts_with("banner"));
        assert_eq!(banner, round == "on", "{:?}", s.texts());
    }
}

/// `Hub` with `body` after a button that switches `on`.
fn hub(body: &str) -> String {
    format!(
        "view Hub {{\n    @State var on = false\n    VStack {{\n        Button(\"Switch\") {{ on = !on }}\n        {body}\n    }}\n}}\n"
    )
}

#[test]
fn in_a_stack() {
    keeps_its_state(&hub(
        "VStack { if on { Text(\"banner\") }\n VStack { Counter() } }",
    ));
    keeps_its_state(&hub("if on { VStack { Text(\"banner\") } }\n Counter()"));
}

#[test]
fn after_a_for_each_that_grows() {
    keeps_its_state(&hub(
        "ForEach(on ? [\"banner\"] : []) { t in Counter(name: t) }\n Counter()",
    ));
}

#[test]
fn at_the_root_of_a_view() {
    keeps_its_state(&format!(
        "view Page {{ @Param var on: Bool = false\n if on {{ Text(\"banner\") }}\n Counter() }}\n{}",
        hub("Page(on: on)")
    ));
}

#[test]
fn at_the_root_of_a_closure() {
    keeps_its_state(&hub(
        "GeometryReader { area in\n if on { Text(\"banner\") }\n Counter() }",
    ));
}

#[test]
fn in_the_content_of_a_slot() {
    keeps_its_state(&format!(
        "view Card {{ @Slot content\n Slot(content) }}\n{}",
        hub("Card { if on { Text(\"banner\") }\n Counter() }")
    ));
}

#[test]
fn in_a_lazy_stack() {
    keeps_its_state(&hub("LazyVStack { if on { Text(\"banner\") }\n Counter() }"));
}

#[test]
fn in_a_list() {
    keeps_its_state(&hub("List { if on { Text(\"banner\") }\n Counter() }"));
}

#[test]
fn in_a_form() {
    keeps_its_state(&hub("Form { if on { Text(\"banner\") }\n Counter() }"));
}

#[test]
fn in_a_row_of_a_list() {
    keeps_its_state(&hub(
        "List { ForEach(0..<1) { i in\n if on { Text(\"banner\") }\n Counter() } }",
    ));
}

#[test]
fn rows_keep_their_own_state_when_a_row_appears_before_them() {
    for list in ["List", "LazyVStack"] {
        let mut s = show(&hub(&format!(
            "{list} {{ if on {{ Text(\"banner\") }}\n ForEach([\"a\", \"b\"]) {{ x in Counter(name: x) }}\n ForEach([\"c\", \"d\"]) {{ x in Counter(name: x) }} }}"
        )));
        click(&mut s, "b 0");
        click(&mut s, "c 0");
        click(&mut s, "Switch");
        for text in ["banner", "a 0", "b 1", "c 1", "d 0"] {
            assert!(has(&s, text), "{list}: {text} in {:?}", s.texts());
        }
    }
}

/// The two branches of an `if` / `else` share their place, as before.
#[test]
fn both_branches_of_a_condition_are_the_same_view() {
    let mut s = show(&hub("if on { Counter() } else { Counter() }"));
    click(&mut s, "n 0");
    click(&mut s, "Switch");
    assert!(has(&s, "n 1"), "{:?}", s.texts());
}
