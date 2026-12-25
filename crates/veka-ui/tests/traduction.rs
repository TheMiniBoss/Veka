//! Translations (`.vktrad` catalogs), plurals and the formats of a country.

use veka_ui::prelude::*;
use veka_ui::{
    FormatArg, InputEvent, StringCatalog, add_string_catalog, clear_string_catalogs, localized_format_in,
    set_system_locale,
};

const CATALOG: &str = r#"{
  "sourceLanguage": "en",
  "version": "1.0",
  "strings": {
    "Hello": {
      "localizations": {
        "fr": { "stringUnit": { "state": "translated", "value": "Bonjour" } },
        "de": { "stringUnit": { "state": "translated", "value": "Hallo" } }
      }
    },
    "Save": {
      "localizations": {
        "fr": { "stringUnit": { "state": "translated", "value": "Enregistrer" } }
      }
    },
    "%lld files": {
      "localizations": {
        "en": { "variations": { "plural": {
          "one": { "stringUnit": { "state": "translated", "value": "%lld file" } },
          "other": { "stringUnit": { "state": "translated", "value": "%lld files" } }
        } } },
        "fr": { "variations": { "plural": {
          "one": { "stringUnit": { "state": "translated", "value": "%lld fichier" } },
          "other": { "stringUnit": { "state": "translated", "value": "%lld fichiers" } }
        } } }
      }
    },
    "%@ has %lld points": {
      "localizations": {
        "fr": { "stringUnit": { "state": "translated", "value": "%2$lld points pour %1$@" } }
      }
    }
  }
}"#;

fn surface(view: Element) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    s
}

fn setup(locale: &str) {
    clear_string_catalogs();
    add_string_catalog(StringCatalog::parse(CATALOG).unwrap());
    set_system_locale(Locale::new(locale));
}

#[test]
fn catalog_reads_xcstrings() {
    let c = StringCatalog::parse(CATALOG).unwrap();
    assert_eq!(c.source_language, "en");
    assert_eq!(c.languages(), vec!["de", "en", "fr"]);
    assert!(StringCatalog::parse("not json").is_err());
}

#[test]
fn texts_follow_the_system_language() {
    setup("fr-FR");
    let s = surface(component(|| {
        VStack![
            Text("Hello"),
            Text(Verbatim("Hello")),
            Button("Save", || {}),
            Text("Not in the catalog"),
        ]
    }));
    assert_eq!(
        s.texts(),
        vec!["Bonjour", "Hello", "Enregistrer", "Not in the catalog"]
    );
    clear_string_catalogs();
    set_system_locale(Locale::new("en-US"));
}

#[test]
fn a_region_falls_back_to_its_language() {
    setup("de-AT");
    let s = surface(component(|| Text("Hello")));
    assert_eq!(s.texts(), vec!["Hallo"]);
    setup("es-ES");
    let s = surface(component(|| Text("Hello")));
    assert_eq!(s.texts(), vec!["Hello"]);
    clear_string_catalogs();
    set_system_locale(Locale::new("en-US"));
}

#[test]
fn locale_modifier_changes_the_language_below() {
    setup("en-US");
    let s = surface(VStack![
        component(|| Text("Hello")),
        component(|| Text("Hello")).locale(Locale::new("fr")),
    ]);
    assert_eq!(s.texts(), vec!["Hello", "Bonjour"]);
    clear_string_catalogs();
}

/// The rows of a lazy container are built when they come into view: they read the environment above them
/// (the language, the string table) like the views built at once.
#[test]
fn lazy_rows_are_translated() {
    setup("en");
    let s = surface(
        component(|| {
            ScrollView![LazyVStack![ForEach::from_fn(3, |i| {
                Text(if i == 0 { "Save" } else { "Hello" }.to_string()).id(i as i64)
            })]]
        })
        .locale(Locale::new("fr")),
    );
    assert_eq!(s.texts(), vec!["Enregistrer", "Bonjour", "Bonjour"]);
    clear_string_catalogs();
}

/// What is painted once the pointer has rested on the button of `view`, tooltip included.
fn painted_with_tooltip(view: Element) -> String {
    let mut s = surface(view);
    let position = s.rects_of("Button")[0].center();
    s.handle(InputEvent::PointerMoved { position });
    s.frame_at(veka_foundation::Instant::from_nanos(1_000_000_000));
    let painted = format!(
        "{:?}",
        s.frame_at(veka_foundation::Instant::from_nanos(3_000_000_000))
    );
    // The shapes and the glyphs; the fonts after them are numbered apart for each surface.
    painted.split("fonts:").next().unwrap_or_default().to_owned()
}

/// A tooltip is a text of the app too, as SwiftUI's `.help`.
#[test]
fn tooltips_are_translated() {
    setup("fr");
    let tooltip =
        |help: &'static str| painted_with_tooltip(component(move || Button("Save", || {}).help(help)));
    // "Bonjour" is in no catalog: it is painted as written.
    assert_ne!(tooltip("Bonjour"), tooltip("Bonsoir"));
    assert_eq!(tooltip("Hello"), tooltip("Bonjour"));
    clear_string_catalogs();
}

#[test]
fn plurals_and_reordered_values() {
    setup("en-US");
    let fr = Locale::new("fr-FR");
    let en = Locale::new("en-US");
    assert_eq!(localized_format_in("%lld files", &[1.into()], &en), "1 file");
    assert_eq!(localized_format_in("%lld files", &[3.into()], &en), "3 files");
    assert_eq!(localized_format_in("%lld files", &[0.into()], &fr), "0 fichier");
    assert_eq!(
        localized_format_in("%lld files", &[1200.into()], &fr),
        "1\u{202F}200 fichiers"
    );
    let args = [FormatArg::from("Ana"), FormatArg::from(12)];
    assert_eq!(
        localized_format_in("%@ has %lld points", &args, &fr),
        "12 points pour Ana"
    );
    assert_eq!(
        localized_format_in("%@ has %lld points", &args, &en),
        "Ana has 12 points"
    );
    let s = surface(component(|| Text(LocalizedStringKey::new("%lld files").arg(2))).locale(fr.clone()));
    // `.locale` reaches the views evaluated below it: the component is.
    assert_eq!(s.texts(), vec!["2 fichiers"]);
    clear_string_catalogs();
}

#[test]
fn formats_of_the_view() {
    set_system_locale(Locale::new("fr-FR"));
    let s = surface(component(|| {
        VStack![
            Text(Formatted::decimal(1234.5, 2)),
            Text(Formatted::date(Date::new(2026, 12, 20).unwrap(), DateStyle::Long)),
        ]
    }));
    assert_eq!(s.texts(), vec!["1\u{202F}234,50", "20 décembre 2026"]);
    set_system_locale(Locale::new("en-US"));
}

#[test]
fn plural_rules() {
    use veka_ui::{PluralCategory::*, plural_category};
    assert_eq!(plural_category("en", 1.0), One);
    assert_eq!(plural_category("en", 0.0), Other);
    assert_eq!(plural_category("fr", 0.0), One);
    assert_eq!(plural_category("fr", 1.5), One);
    assert_eq!(plural_category("ru", 22.0), Few);
    assert_eq!(plural_category("ru", 25.0), Many);
    assert_eq!(plural_category("ar", 2.0), Two);
    assert_eq!(plural_category("ja", 1.0), Other);
    assert_eq!(
        Locale::new("ar-EG").layout_direction(),
        LayoutDirection::RightToLeft
    );
    assert_eq!(Locale::new("fr_FR.UTF-8").identifier(), "fr-FR");
}

#[test]
fn right_to_left_mirrors_the_layout() {
    let view = || {
        HStack![
            Text(Verbatim("A")).frame(50.0, 20.0),
            Text(Verbatim("B")).frame(50.0, 20.0),
        ]
        .frame(200.0, 20.0)
    };
    let ltr = surface(view());
    let rtl = surface(view().layout_direction(LayoutDirection::RightToLeft));
    let (a, b) = (ltr.rects_of("Text")[0], ltr.rects_of("Text")[1]);
    let (ra, rb) = (rtl.rects_of("Text")[0], rtl.rects_of("Text")[1]);
    assert!(a.origin.x < b.origin.x, "{a:?} {b:?}");
    assert!(ra.origin.x > rb.origin.x, "{ra:?} {rb:?}");
    // The same places, seen in a mirror around the middle of the window.
    // (The 400-point window: the stack is in its middle.)
    let mid = 200.0;
    assert!(
        (ra.origin.x + ra.size.width - (2.0 * mid - a.origin.x)).abs() < 0.5,
        "{ra:?} {a:?}"
    );
    // Arabic reads right to left by itself.
    let ar = surface(view().locale(Locale::new("ar")));
    assert!(ar.rects_of("Text")[0].origin.x > ar.rects_of("Text")[1].origin.x);
}

/// The texts of `ContentUnavailableView::search`, with and without a search text.
fn search_views() -> Vec<String> {
    surface(component(|| {
        VStack![
            ContentUnavailableView::search("veka").into_element(),
            ContentUnavailableView::search("").into_element(),
        ]
    }))
    .texts()
}

#[test]
fn the_framework_s_texts_follow_an_app_that_speaks_the_language() {
    // The app's catalog has French, but no entry for the search view: the framework has its own.
    setup("fr-FR");
    let texts = search_views();
    for expected in [
        "Aucun résultat pour « veka »",
        "Aucun résultat",
        "Vérifier l’orthographe ou essayer une autre recherche.",
    ] {
        assert!(texts.iter().any(|t| t == expected), "{expected} in {texts:?}");
    }
    assert!(!texts.iter().any(|t| t.starts_with("Check")), "{texts:?}");
    // An app without that language stays whole in English.
    clear_string_catalogs();
    let texts = search_views();
    assert!(texts.iter().any(|t| t == "No Results for “veka”"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "No Results"), "{texts:?}");
}

#[test]
fn the_copy_button_of_a_code_block_follows_the_language() {
    setup("fr-FR");
    let s = surface(MarkdownView("```rust\nlet a = 1;\n```"));
    let texts = s.texts();
    assert!(texts.iter().any(|t| t == "Copier"), "{texts:?}");
    clear_string_catalogs();
    set_system_locale(Locale::new("en-US"));
}

#[test]
fn the_standard_menus_follow_the_language_of_the_view() {
    use veka_foundation::menu::MenuItem;
    // The system is in English; the view that declares the commands is in French.
    setup("en-US");
    set_app_name("Notes");
    let view = component(|| Text("Body").commands(vec![CommandMenu("Save", vec![Button("Hello", || {})])]));
    let mut s = surface(view.locale(Locale::new("fr-FR")));
    let bar = s.menu_bar_for(true);
    let titles: Vec<&str> = bar.menus.iter().map(|m| m.title.as_str()).collect();
    let french = [
        "Notes",
        "Fichier",
        "Édition",
        "Présentation",
        "Enregistrer",
        "Fenêtre",
    ];
    assert_eq!(titles, french);
    let lines: Vec<&str> = bar
        .menus
        .iter()
        .flat_map(|m| &m.items)
        .filter_map(|i| match i {
            MenuItem::Action { title, .. } => Some(title.as_str()),
            _ => None,
        })
        .collect();
    for line in [
        "Quitter Notes",
        "Fermer",
        "Annuler",
        "Tout sélectionner",
        "Bonjour",
    ] {
        assert!(lines.contains(&line), "{line} in {lines:?}");
    }
    // A window without commands takes the language around its content.
    let mut s = surface(component(|| Text("Body")).locale(Locale::new("fr-FR")));
    let bar = s.menu_bar_for(true);
    assert_eq!(bar.menus[1].title, "Fichier");
    // In English, the menus keep their words.
    let mut s = surface(component(|| Text("Body").commands(vec![])));
    let bar = s.menu_bar_for(true);
    let titles: Vec<&str> = bar.menus.iter().map(|m| m.title.as_str()).collect();
    assert_eq!(titles, ["Notes", "File", "Edit", "View", "Window"]);
}

/// The step that a text field registers is named by the framework: the Undo line is in one language.
#[test]
fn undo_typing_is_translated() {
    setup("fr-FR");
    let m = UndoManager::new();
    m.register("Typing", || {});
    assert_eq!(m.undo_menu_title(), "Annuler la saisie");
}
