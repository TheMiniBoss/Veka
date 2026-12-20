//! `.accessibilityLabel` and `.accessibilityHint` in `.vk`.

use veka_lang::Program;
use veka_ui::prelude::*;

#[test]
fn labels_and_hints_are_kept_on_their_views() {
    let p = Program::new(
        "view Vue {
    VStack {
        Button(\"×\") { }
            .accessibilityLabel(\"Delete\")
            .accessibilityHint(\"Moves the file to the Trash\")
        Image(systemName: \"star\").accessibilityLabel(\"Favorite\")
        Text(\"plain\")
    }
}",
    );
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(300.0, 200.0), 1.0);
    s.frame();
    let e = s.accessibility_elements();
    assert_eq!(e.len(), 2, "{e:?}");
    assert_eq!(e[0].label.as_deref(), Some("Delete"));
    assert_eq!(e[0].hint.as_deref(), Some("Moves the file to the Trash"));
    assert_eq!(e[1].label.as_deref(), Some("Favorite"));
    assert_eq!(e[1].hint, None);
    // The modifiers change nothing on screen: the button keeps its place.
    let button = s.rects_of("Button")[0];
    assert_eq!(e[0].rect, button);
}
