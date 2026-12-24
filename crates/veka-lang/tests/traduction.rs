//! Texts of `.vk` translated by a `.vktrad` catalog, interpolations by their keys (`%lld`, `%@`).

use veka_lang::Program;
use veka_ui::prelude::*;
use veka_ui::{StringCatalog, add_string_catalog, clear_string_catalogs, set_system_locale};

const CATALOG: &str = r#"{
  "sourceLanguage": "en",
  "strings": {
    "Hello **world**": { "localizations": { "fr": { "stringUnit": { "state": "translated", "value": "Bonjour **monde**" } } } },
    "Save": { "localizations": { "fr": { "stringUnit": { "state": "translated", "value": "Enregistrer" } } } },
    "%lld files": { "localizations": { "fr": { "variations": { "plural": {
      "one": { "stringUnit": { "state": "translated", "value": "%lld fichier" } },
      "other": { "stringUnit": { "state": "translated", "value": "%lld fichiers" } }
    } } } } },
    "%@ apples": { "localizations": { "fr": { "variations": { "plural": {
      "one": { "stringUnit": { "state": "translated", "value": "%@ pomme" } },
      "other": { "stringUnit": { "state": "translated", "value": "%@ pommes" } }
    } } } } },
    "Hi %@": { "localizations": { "fr": { "stringUnit": { "state": "translated", "value": "Salut %@" } } } }
  }
}"#;

const SRC: &str = r#"view App {
    @State var count = 3
    @State var name = "Ana"
    VStack {
        Text("Hello **world**")
        Button("Save") { count += 1 }
        Text("\(count) files")
        Text("Hi \(name)")
        Text(name)
        Text("\(count) apples")
    }
}
"#;

#[test]
fn vk_texts_are_translated() {
    clear_string_catalogs();
    add_string_catalog(StringCatalog::parse(CATALOG).unwrap());
    set_system_locale(Locale::new("fr-FR"));
    let p = Program::new(SRC);
    let e: Vec<String> = p.errors().iter().map(ToString::to_string).collect();
    assert!(e.is_empty(), "{e:?}");
    let mut s = Surface::new(p.view("App"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    assert_eq!(
        s.texts(),
        vec![
            "Bonjour monde",
            "Enregistrer",
            "3 fichiers",
            "Salut Ana",
            "Ana",
            "3 pommes"
        ]
    );
    clear_string_catalogs();
    set_system_locale(Locale::new("en-US"));
}

#[test]
fn the_guide_example_reads() {
    // A Windows checkout may end its lines with `\r\n`.
    let guide = include_str!("../../../site/content/fr/docs/guides/localization.md").replace("\r\n", "\n");
    let src = guide
        .split("```vk tab\n")
        .nth(1)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    let p = Program::new(src);
    let e: Vec<String> = p.errors().iter().map(ToString::to_string).collect();
    assert!(e.is_empty(), "{e:?}");
    let mut s = Surface::new(p.view("Fichiers"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    assert_eq!(s.texts(), vec!["Hello", "3 files", "Ana"]);
}

#[test]
fn a_string_table_and_a_locale_scope_the_translations() {
    clear_string_catalogs();
    veka_ui::add_string_catalog_to("editor", StringCatalog::parse(CATALOG).unwrap());
    // The modifiers apply to the views inside: `Inner`'s body is read under them.
    let src = r#"view App {
    Inner()
        .stringTable("editor")
        .locale("fr")
}
view Inner {
    @State var label = "Save"
    VStack {
        Text("Save")
        Button(label) { }
        Text(String(localized: label))
        Plain()
            .stringTable("")
    }
}
view Plain {
    Text("Save")
}
"#;
    let p = Program::new(src);
    let e: Vec<String> = p.errors().iter().map(ToString::to_string).collect();
    assert!(e.is_empty(), "{e:?}");
    let mut s = Surface::new(p.view("App"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    // A title worked out by the code stays as it is, unless asked; the inner table is the app's own.
    assert_eq!(s.texts(), vec!["Enregistrer", "Save", "Enregistrer", "Save"]);
    clear_string_catalogs();
}

#[test]
fn a_field_placeholder_written_between_quotes_is_translated() {
    clear_string_catalogs();
    add_string_catalog(StringCatalog::parse(CATALOG).unwrap());
    set_system_locale(Locale::new("fr-FR"));
    let p = Program::new(
        r#"view App {
    @State var text = ""
    @State var key = "Save"
    @State var number = 1.0
    VStack {
        TextField("Save", text: $text)
        TextField(key, text: $text)
        SecureField("Save", text: $text)
        TextField("Save", value: $number, format: .number)
    }
}
"#,
    );
    let mut s = Surface::new(p.view("App"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    let shown: Vec<String> = s
        .accessibility_update()
        .nodes
        .iter()
        .filter_map(|(_, n)| n.placeholder().map(str::to_string))
        .collect();
    assert_eq!(shown, ["Enregistrer", "Save", "Enregistrer", "Enregistrer"]);
    clear_string_catalogs();
    set_system_locale(Locale::new("en-US"));
}

/// What an action writes is in the language of its view (`.locale`), as what the view shows itself.
#[test]
fn an_action_writes_in_the_language_of_its_view() {
    clear_string_catalogs();
    add_string_catalog(StringCatalog::parse(CATALOG).unwrap());
    let p = Program::new(
        r#"view App {
    Page().locale("fr")
}
view Page {
    @State var files = ""
    @State var save = ""
    VStack {
        Button("Go") {
            files = "\(2) files"
            save = String(localized: "Save")
        }
        Text(files)
        Text(save)
    }
}
"#,
    );
    let e: Vec<String> = p.errors().iter().map(ToString::to_string).collect();
    assert!(e.is_empty(), "{e:?}");
    let mut s = Surface::new(p.view("App"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    let position = s.rects_of("Button")[0].center();
    s.handle(veka_ui::InputEvent::PointerDown {
        position,
        button: veka_ui::PointerButton::Primary,
    });
    s.handle(veka_ui::InputEvent::PointerUp {
        position,
        button: veka_ui::PointerButton::Primary,
    });
    s.frame();
    assert_eq!(s.texts(), vec!["Go", "2 fichiers", "Enregistrer"]);
    clear_string_catalogs();
}

/// A text the code works out from constants follows a change of language: `String(localized:)`, an
/// interpolation and a function that holds one are not kept from their first evaluation.
#[test]
fn a_change_of_language_reaches_the_texts_worked_out_by_the_code() {
    clear_string_catalogs();
    add_string_catalog(StringCatalog::parse(CATALOG).unwrap());
    set_system_locale(Locale::new("en-US"));
    let p = Program::new(
        r#"func saveTitle(shown: Bool) -> String {
    shown ? String(localized: "Save") : ""
}
view App {
    @State var language = "en"
    VStack {
        Button("Go") { language = "fr" }
        Page()
            .locale(language)
    }
}
view Page {
    VStack {
        Text(String(localized: "Save"))
        Text(saveTitle(shown: true))
        Text("\(2) files")
    }
}
"#,
    );
    let e: Vec<String> = p.errors().iter().map(ToString::to_string).collect();
    assert!(e.is_empty(), "{e:?}");
    let mut s = Surface::new(p.view("App"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    assert_eq!(s.texts(), vec!["Go", "Save", "Save", "2 files"]);
    let position = s.rects_of("Button")[0].center();
    s.handle(veka_ui::InputEvent::PointerDown {
        position,
        button: veka_ui::PointerButton::Primary,
    });
    s.handle(veka_ui::InputEvent::PointerUp {
        position,
        button: veka_ui::PointerButton::Primary,
    });
    s.frame();
    assert_eq!(s.texts(), vec!["Go", "Enregistrer", "Enregistrer", "2 fichiers"]);
    clear_string_catalogs();
}

/// Choosing a language for the first time, over the system's (`.locale("")`), keeps the views inside as
/// they are: what they hold stays.
#[test]
fn choosing_a_language_keeps_the_state_of_the_views() {
    let p = Program::new(
        r#"view App {
    @State var language = ""
    VStack {
        Button("Go") { language = "fr" }
        Counter()
            .locale(language)
    }
}
view Counter {
    @State var count = 0
    Button("\(count)") { count += 1 }
}
"#,
    );
    let e: Vec<String> = p.errors().iter().map(ToString::to_string).collect();
    assert!(e.is_empty(), "{e:?}");
    let mut s = Surface::new(p.view("App"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    let click = |s: &mut Surface, i: usize| {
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
    };
    click(&mut s, 1);
    assert_eq!(s.texts(), vec!["Go", "1"]);
    click(&mut s, 0);
    assert_eq!(s.texts(), vec!["Go", "1"]);
}
