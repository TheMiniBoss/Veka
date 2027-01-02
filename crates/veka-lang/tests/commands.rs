//! The menus of the app in `.vk`: `.commands`, `CommandMenu`, `CommandGroup` and `MenuBar`.

use veka_foundation::menu::MenuItem;
use veka_lang::Program;
use veka_ui::prelude::*;

fn surface(src: &str, view: &str) -> Surface {
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view(view));
    s.resize(Size::new(700.0, 500.0), 1.0);
    for _ in 0..5 {
        s.frame();
    }
    s
}

const NOTES: &str = r#"view Vue {
    @State var count = 0
    @State var wrap = false

    VStack {
        MenuBar()
        Text("Count: \(count)")
    }
    .commands {
        CommandMenu("Tools") {
            Button("Count words") { count += 1 }
                .keyboardShortcut("k")
            Toggle("Wrap lines", isOn: $wrap)
        }
        CommandGroup(replacing: .help) {
            Button("Guide") { }
        }
        CommandGroup(after: .newItem) {
            Button("New from clipboard") { }
        }
    }
}
"#;

fn titles(items: &[MenuItem]) -> Vec<String> {
    items
        .iter()
        .map(|i| match i {
            MenuItem::Action { title, .. } | MenuItem::Submenu { title, .. } | MenuItem::Header(title) => {
                title.clone()
            }
            MenuItem::Separator => "-".into(),
        })
        .collect()
}

#[test]
fn the_menus_of_an_app_in_vk() {
    let mut s = surface(NOTES, "Vue");
    let bar = s.menu_bar_for(false);
    let names: Vec<&str> = bar.menus.iter().map(|m| m.title.as_str()).collect();
    assert_eq!(names, ["File", "Edit", "Tools", "Help"]);
    assert_eq!(titles(&bar.menus[0].items), ["New from clipboard", "-", "Exit"]);
    assert_eq!(titles(&bar.menus[2].items), ["Count words", "Wrap lines"]);
    assert_eq!(titles(&bar.menus[3].items), ["Guide"]);
    let MenuItem::Action { id, shortcut, .. } = &bar.menus[2].items[0] else {
        panic!()
    };
    assert_eq!(
        *shortcut,
        Some((KeyEquivalent::Character('k'), Modifiers::COMMAND))
    );
    s.perform_menu_item(*id);
    s.frame();
    assert!(s.texts().contains(&"Count: 1".to_string()), "{:?}", s.texts());
    // The bar drawn by Veka shows the titles.
    for t in ["File", "Edit", "Tools", "Help"] {
        assert!(s.texts().contains(&t.to_string()), "{t}");
    }
}

/// A dot is a key like another (Cmd+. stops a run), not the start of a key's name.
#[test]
fn a_dot_is_a_shortcut_key() {
    let mut s = surface(&NOTES.replace(r#"("k")"#, r#"(".")"#), "Vue");
    let bar = s.menu_bar_for(false);
    let MenuItem::Action { shortcut, .. } = &bar.menus[2].items[0] else {
        panic!()
    };
    assert_eq!(
        *shortcut,
        Some((KeyEquivalent::Character('.'), Modifiers::COMMAND))
    );
    for pressed in [true, false] {
        s.handle(veka_ui::InputEvent::Key {
            key: KeyEquivalent::Character('.'),
            modifiers: Modifiers::COMMAND,
            pressed,
            repeat: false,
        });
    }
    s.frame();
    assert!(s.texts().contains(&"Count: 1".to_string()), "{:?}", s.texts());
}

/// The `.vk` example of the site's guide, read from the page itself.
#[test]
fn the_example_of_the_guide() {
    let page = include_str!("../../../site/content/fr/docs/guides/app-menus.md").replace("\r\n", "\n");
    let start = page.find("```vk tab\n").expect("a .vk example") + "```vk tab\n".len();
    let src = &page[start..start + page[start..].find("```").unwrap()];
    let mut s = surface(src, "BlocNotes");
    let bar = s.menu_bar_for(false);
    let names: Vec<&str> = bar.menus.iter().map(|m| m.title.as_str()).collect();
    assert_eq!(names, ["File", "Edit", "Outils", "Help"]);
    assert_eq!(
        titles(&bar.menus[2].items),
        ["Compter les mots", "Retour à la ligne"]
    );
    for pressed in [true, false] {
        s.handle(veka_ui::InputEvent::Key {
            key: KeyEquivalent::Character('k'),
            modifiers: Modifiers::COMMAND,
            pressed,
            repeat: false,
        });
    }
    s.frame();
    assert!(
        s.texts().contains(&"Mots comptés : 1".to_string()),
        "{:?}",
        s.texts()
    );
}
