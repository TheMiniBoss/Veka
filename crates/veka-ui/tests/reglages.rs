//! Settings that outlive the app: `AppStorage`, `SceneStorage` and their store, `UserDefaults`.

use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton, Storable, StorageValue};

fn click_text(s: &mut Surface, text: &str) {
    let texts = s.texts();
    let i = texts
        .iter()
        .position(|x| x == text)
        .unwrap_or_else(|| panic!("{text} in {texts:?}"));
    let p = s.rects_of("Text")[i].center();
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerDown { position: p, button });
    s.handle(InputEvent::PointerUp { position: p, button });
    s.frame();
}

fn surface(view: Element) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    s
}

fn has(s: &Surface, t: &str) -> bool {
    s.texts().iter().any(|x| x == t)
}

fn counter(label: &'static str, store: UserDefaults) -> Element {
    component(move || {
        let mut count = AppStorage::new_in("count", 0_i64, &store);
        Button(format!("{label} {}", count.get()), move || count += 1)
    })
}

#[test]
fn views_with_the_same_key_share_the_value() {
    let store = UserDefaults::in_memory();
    let mut a = surface(counter("a", store.clone()));
    let mut b = surface(counter("b", store.clone()));
    click_text(&mut a, "a 0");
    click_text(&mut a, "a 1");
    assert_eq!(store.get::<i64>("count"), Some(2));
    b.frame();
    assert!(has(&b, "b 2"), "{:?}", b.texts());
    // Forgotten: back to the default.
    store.remove("count");
    a.frame();
    assert!(has(&a, "a 0"), "{:?}", a.texts());
    // Set from outside a view.
    store.set("count", &7_i64);
    b.frame();
    assert!(has(&b, "b 7"), "{:?}", b.texts());
}

#[test]
fn default_app_storage_and_the_standard_store() {
    let mine = UserDefaults::in_memory();
    let view = component(|| {
        let name = AppStorage::new("name", String::from("Ada"));
        VStack![
            Text(name.get()),
            Button("Rename", move || name.set("Grace".into())),
        ]
    })
    .default_app_storage(mine.clone());
    let mut s = surface(view);
    assert!(has(&s, "Ada"));
    click_text(&mut s, "Rename");
    assert!(has(&s, "Grace"), "{:?}", s.texts());
    assert_eq!(mine.get::<String>("name").as_deref(), Some("Grace"));
    assert_eq!(UserDefaults::standard().get::<String>("name"), None);
}

#[test]
fn the_values_are_found_again_in_the_file() {
    let dir = std::env::temp_dir().join(format!("veka-settings-{}", std::process::id()));
    let path = dir.join("settings.json");
    let _ = std::fs::remove_file(&path);
    {
        let store = UserDefaults::file(&path);
        let mut s = surface(counter("c", store.clone()));
        click_text(&mut s, "c 0");
        store.set("color", &Color::rgba(1.0, 0.5, 0.0, 1.0));
        store.set("day", &Date::new(2026, 12, 20).unwrap());
        store.set("tags", &vec![String::from("a"), String::from("b")]);
        store.flush();
    }
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("\"count\": 1"), "{text}");
    let store = UserDefaults::file(&path);
    assert_eq!(store.get::<i64>("count"), Some(1));
    assert_eq!(store.get::<Color>("color"), Some(Color::rgba(1.0, 0.5, 0.0, 1.0)));
    assert_eq!(store.get::<Date>("day"), Date::new(2026, 12, 20));
    assert_eq!(
        store.get::<Vec<String>>("tags"),
        Some(vec!["a".into(), "b".into()])
    );
    // A value of another type: the default.
    assert_eq!(store.get::<bool>("count"), None);
    let s = surface(counter("c", store.clone()));
    assert!(has(&s, "c 1"), "{:?}", s.texts());
    drop(s);
    drop(store);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn each_window_keeps_its_scene_storage() {
    let store = UserDefaults::in_memory();
    let tab = |store: UserDefaults| {
        component(|| {
            let mut tab = SceneStorage::new("tab", 0_i64);
            Button(format!("tab {}", tab.get()), move || tab += 1)
        })
        .default_app_storage(store)
    };
    let mut one = Surface::new(tab(store.clone()));
    one.set_scene_id("editor");
    one.resize(Size::new(300.0, 200.0), 1.0);
    one.frame();
    let mut two = Surface::new(tab(store.clone()));
    two.set_scene_id("editor-2");
    two.resize(Size::new(300.0, 200.0), 1.0);
    two.frame();
    click_text(&mut one, "tab 0");
    two.frame();
    assert!(has(&one, "tab 1"), "{:?} {}", one.texts(), store.to_json());
    assert!(has(&two, "tab 0"));
    // The window opened again finds its value.
    drop(one);
    let mut again = Surface::new(tab(store.clone()));
    again.set_scene_id("editor");
    again.resize(Size::new(300.0, 200.0), 1.0);
    again.frame();
    assert!(has(&again, "tab 1"), "{:?}", again.texts());
    assert!(store.to_json().contains("\"editor\""), "{}", store.to_json());
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Theme {
    Light,
    Dark,
}

impl Storable for Theme {
    fn to_storage(&self) -> StorageValue {
        match self {
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
        .into()
    }
    fn from_storage(value: &StorageValue) -> Option<Self> {
        match value.as_str()? {
            "light" => Some(Theme::Light),
            "dark" => Some(Theme::Dark),
            _ => None,
        }
    }
}

#[test]
fn an_enumeration_is_kept_by_its_raw_value() {
    let store = UserDefaults::in_memory();
    let view = component(|| {
        let theme = AppStorage::new("theme", Theme::Light);
        Toggle(
            "Dark",
            Bind::new(
                move || theme.get() == Theme::Dark,
                move |on| theme.set(if on { Theme::Dark } else { Theme::Light }),
            ),
        )
    })
    .default_app_storage(store.clone());
    let mut s = surface(view);
    let p = s.rects_of("Toggle")[0].center();
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerDown { position: p, button });
    s.handle(InputEvent::PointerUp { position: p, button });
    s.frame();
    assert_eq!(store.value("theme"), Some("dark".into()));
}

/// The Rust example of the site's guide.
#[test]
fn the_example_of_the_guide() {
    fn reglages() -> impl View {
        component(|| {
            let taille = AppStorage::new("fontSize", 14.0);
            let compact = AppStorage::new("compact", false);
            VStack![spacing: if compact.get() { 4.0 } else { 12.0 };
                Text(format!("Taille du texte : {:.0}", taille.get())),
                Slider(taille, 10.0..=24.0),
                Toggle("Mode compact", compact),
            ]
            .padding(16)
        })
    }
    let store = UserDefaults::in_memory();
    store.set("fontSize", &20.0);
    let s = surface(component(reglages).default_app_storage(store));
    assert!(has(&s, "Taille du texte : 20"), "{:?}", s.texts());
}
