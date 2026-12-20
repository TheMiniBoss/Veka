//! `@AppStorage` and `@SceneStorage` in `.vk`.

use veka_lang::Program;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn ok(src: &str) -> Program {
    let p = Program::new(src);
    let e: Vec<String> = p.errors().iter().map(ToString::to_string).collect();
    assert!(e.is_empty(), "{e:?}");
    p
}

fn surface(view: Element, scene: Option<&str>) -> Surface {
    let mut s = Surface::new(view);
    if let Some(id) = scene {
        s.set_scene_id(id);
    }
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

fn has(s: &Surface, t: &str) -> bool {
    s.texts().iter().any(|x| x == t)
}

const SRC: &str = r#"view Settings {
    @AppStorage("fontSize") var size = 14.0
    @AppStorage("name") var name = "Ada"
    @AppStorage("theme") var theme = .light
    @SceneStorage("tab") var tab = 0

    VStack {
        Text("size \(size)")
        Text("name \(name)")
        Text(theme == .dark ? "dark" : "light")
        Text("tab \(tab)")
        Button("Bigger") { size += 2 }
        Button("Dark") { theme = .dark }
        Button("Next tab") { tab += 1 }
    }
}"#;

#[test]
fn stored_states_are_shared_and_kept() {
    let p = ok(SRC);
    let store = UserDefaults::in_memory();
    store.set("name", &String::from("Grace"));
    let mut a = surface(p.view("Settings").default_app_storage(store.clone()), Some("w1"));
    let mut b = surface(p.view("Settings").default_app_storage(store.clone()), Some("w2"));
    assert!(has(&a, "name Grace"), "{:?}", a.texts());
    assert!(has(&a, "size 14.0") || has(&a, "size 14"), "{:?}", a.texts());
    click_text(&mut a, "Bigger");
    click_text(&mut a, "Dark");
    click_text(&mut a, "Next tab");
    assert_eq!(store.get::<f64>("fontSize"), Some(16.0));
    assert_eq!(store.get::<String>("theme").as_deref(), Some("dark"));
    b.frame();
    assert!(has(&b, "dark"), "{:?}", b.texts());
    assert!(has(&b, "size 16.0") || has(&b, "size 16"), "{:?}", b.texts());
    // The tab is the window's own.
    assert!(has(&a, "tab 1"), "{:?}", a.texts());
    assert!(has(&b, "tab 0"), "{:?}", b.texts());
    // A window opened again finds it.
    drop(a);
    let again = surface(p.view("Settings").default_app_storage(store.clone()), Some("w1"));
    assert!(has(&again, "tab 1"), "{:?}", again.texts());
    assert!(has(&again, "dark"));
}

#[test]
fn a_binding_writes_to_the_store() {
    let p = ok(r#"view Prefs {
    @AppStorage("compact") var compact = false
    Toggle("Compact", isOn: $compact)
}"#);
    let store = UserDefaults::in_memory();
    let mut s = surface(p.view("Prefs").default_app_storage(store.clone()), None);
    let at = s.rects_of("Toggle")[0].center();
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerDown { position: at, button });
    s.handle(InputEvent::PointerUp { position: at, button });
    s.frame();
    assert_eq!(store.get::<bool>("compact"), Some(true));
}

#[test]
fn the_printer_keeps_the_attributes() {
    let (m, e) = veka_lang::parse(SRC);
    assert!(e.is_empty(), "{e:?}");
    let text = veka_lang::print(&m);
    assert!(
        text.contains(r#"@AppStorage("fontSize") var size = 14.0"#),
        "{text}"
    );
    assert!(text.contains(r#"@SceneStorage("tab") var tab = 0"#), "{text}");
    let (again, e) = veka_lang::parse(&text);
    assert!(e.is_empty(), "{e:?}");
    assert_eq!(veka_lang::print(&again), text);
}

/// The `.vk` example of the site's guide, read from the page itself.
#[test]
fn the_example_of_the_guide() {
    let page = include_str!("../../../site/content/fr/docs/guides/settings-storage.md").replace("\r\n", "\n");
    let start = page.find("```vk tab\n").expect("a .vk example") + "```vk tab\n".len();
    let src = &page[start..start + page[start..].find("```").unwrap()];
    let p = ok(src);
    let store = UserDefaults::in_memory();
    store.set("fontSize", &18.0);
    let mut s = surface(p.view("Reglages").default_app_storage(store.clone()), None);
    assert!(has(&s, "Taille du texte : 18"), "{:?}", s.texts());
    let at = s.rects_of("Toggle")[0].center();
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerDown { position: at, button });
    s.handle(InputEvent::PointerUp { position: at, button });
    s.frame();
    assert_eq!(store.get::<bool>("compact"), Some(true));
}
