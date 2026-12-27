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

/// The other modifiers in `.vk`, read in the tree given to screen readers.
#[test]
fn the_modifiers_of_swiftui_in_vk() {
    use veka_ui::access::accesskit::{Action, ActionData, ActionRequest, Role, TreeId};
    let p = Program::new(
        r#"view Inbox {
    @State var count = 3
    @State var deleted = false
    VStack {
        Text("Inbox").accessibilityAddTraits(.isHeader)
        Text("decoration").accessibilityHidden()
        HStack {
            Text("Ada")
            Text("10:30")
        }
        .accessibilityElement(children: .combine)
        .accessibilityAction(named: "Delete") { deleted = true }
        Text("\(count)")
            .accessibilityLabel("Unread")
            .accessibilityValue("\(count) messages")
            .accessibilityAdjustableAction { direction in
                if direction == .increment {
                    count += 1
                } else {
                    count -= 1
                }
            }
            .accessibilityIdentifier("unread")
            .accessibilitySortPriority(2)
        Text("Title").accessibilityHeading(.h1)
        Text(deleted ? "deleted" : "kept")
    }
}"#,
    );
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Inbox"));
    s.resize(Size::new(400.0, 400.0), 1.0);
    s.frame();
    let nodes = s.accessibility_update().nodes;
    let find = |l: &str| {
        nodes
            .iter()
            .find(|(_, n)| n.label() == Some(l) || n.value() == Some(l))
            .unwrap_or_else(|| panic!("{l}"))
            .clone()
    };
    assert_eq!(find("Inbox").1.role(), Role::Heading);
    assert!(!nodes.iter().any(|(_, n)| n.value() == Some("decoration")));
    let (row, _) = find("Ada 10:30");
    let (unread_id, unread) = find("Unread, 3 messages");
    assert_eq!(unread.author_id(), Some("unread"));
    assert_eq!(find("Title").1.level(), Some(1));
    let ask = |s: &mut Surface, id, action, data| {
        s.perform_accessibility_action(ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node: id,
            data,
        });
        s.frame();
    };
    ask(&mut s, unread_id, Action::Increment, None);
    assert!(s.texts().contains(&"4".to_owned()), "{:?}", s.texts());
    ask(
        &mut s,
        row,
        Action::CustomAction,
        Some(ActionData::CustomAction(0)),
    );
    assert!(s.texts().contains(&"deleted".to_owned()), "{:?}", s.texts());
}

/// The `.vk` example of the site's guide, read from the page itself.
#[test]
fn the_example_of_the_guide() {
    use veka_ui::access::accesskit::{Action, ActionRequest, Role, TreeId};
    let page = include_str!("../../../site/content/fr/docs/guides/accessibility.md").replace("\r\n", "\n");
    let start = page.find("```vk tab\n").expect("a .vk example") + "```vk tab\n".len();
    let src = &page[start..start + page[start..].find("```").unwrap()];
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Avis"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    let nodes = s.accessibility_update().nodes;
    let find = |l: &str| {
        nodes
            .iter()
            .find(|(_, n)| n.label() == Some(l) || n.value() == Some(l))
            .unwrap_or_else(|| panic!("{l}: {nodes:?}"))
            .clone()
    };
    assert_eq!(find("Votre avis").1.role(), Role::Heading);
    assert_eq!(find("Effacer la note").1.role(), Role::Button);
    let (note, _) = find("Note, 3 sur 5");
    s.perform_accessibility_action(ActionRequest {
        action: Action::Increment,
        target_tree: TreeId::ROOT,
        target_node: note,
        data: None,
    });
    s.frame();
    assert!(s.texts().contains(&"4 étoiles".to_owned()), "{:?}", s.texts());
}

/// A switch of one's own: `.isToggle`, with `.isSelected` when it is on.
#[test]
fn a_drawn_switch_says_whether_it_is_on() {
    use veka_ui::access::accesskit::{Role, Toggled};
    for (on, state) in [(true, Toggled::True), (false, Toggled::False)] {
        let p = Program::new(&format!(
            "view Vue {{\n    @State var on = {on}\n    Capsule().frame(width: 40, height: 20).onTapGesture {{ on.toggle() }}\n        .accessibilityElement(children: .ignore)\n        .accessibilityLabel(\"Night\")\n        .accessibilityAddTraits(.isToggle)\n        .accessibilityAddTraits(on ? .isSelected : .isToggle)\n}}\n"
        ));
        assert!(p.errors().is_empty(), "{:?}", p.errors());
        let mut s = Surface::new(p.view("Vue"));
        s.resize(Size::new(300.0, 200.0), 1.0);
        s.frame();
        assert!(p.errors().is_empty(), "{:?}", p.errors());
        let update = s.accessibility_update();
        let (_, node) = update
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some("Night"))
            .unwrap();
        assert_eq!(node.role(), Role::Switch);
        assert_eq!(node.toggled(), Some(state));
        assert_eq!(node.is_selected(), None);
        assert!(node.supports_action(veka_ui::access::accesskit::Action::Click));
    }
}
