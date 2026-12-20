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
