//! The Rust example of the site's guide "Traduire une app" builds (it is not run: it opens a window).
#![cfg(feature = "app")]

use veka::prelude::*;

#[allow(dead_code)]
fn main_of_the_guide() {
    App::new()
        .strings("Ressources/Localizable.vktrad")
        .window("Fichiers", || {
            let n = 3;
            VStack![
                Text("Hello"),
                Text(LocalizedStringKey::new("%lld files").arg(n)),
                Text(Verbatim("Hello")),
            ]
        })
        .run()
        .unwrap();
}

#[test]
fn formats_of_the_table() {
    use veka::ui::{DateStyle, Formatted, Locale};
    let s = Surface::new(
        component(|| {
            VStack![
                Text(Formatted::decimal(1234.5, 2)),
                Text(Formatted::currency(1234.5, "EUR")),
                Text(Formatted::date(Date::new(2026, 12, 20).unwrap(), DateStyle::Long)),
                Text(Formatted::list(&["a", "b", "c"])),
            ]
        })
        .locale(Locale::new("fr-FR")),
    );
    let mut s = s;
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    assert_eq!(
        s.texts(),
        vec![
            "1\u{202F}234,50",
            "1\u{202F}234,50\u{a0}€",
            "20 décembre 2026",
            "a, b et c"
        ]
    );
}
