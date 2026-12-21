//! The Rust example of the site's guide "Barre des menus, notifications et orthographe" builds, and the
//! guide shows it as written here.
#![cfg(feature = "app")]

use veka::prelude::*;

#[allow(dead_code)]
fn main_of_the_guide() {
    App::new()
        .menu_bar_extra("Timer", "bolt", || {
            let running = State::new(false);
            vec![
                Toggle("Running", running),
                Button("Notify me", || {
                    Notifications::post(Notification::new("Break time", "Stand up for five minutes."));
                }),
                Divider(),
                Button("Quit", quit_app),
            ]
        })
        .window("Notes", || {
            let note = State::new(String::new());
            TextEditor(note).spell_checking(true).frame(400, 300)
        })
        .run()
        .unwrap();
}

#[test]
fn the_guide_shows_this_example() {
    let guide = include_str!("../../../site/content/fr/docs/guides/system-services.md").replace("\r\n", "\n");
    for line in [
        ".menu_bar_extra(\"Timer\", \"bolt\", || {",
        "Notifications::post(Notification::new(\"Break time\", \"Stand up for five minutes.\"));",
        "TextEditor(note).spell_checking(true).frame(400, 300)",
        "veka_app_menu_bar_extra(app, \"Timer\", \"bolt\", setup, menu, NULL);",
    ] {
        assert!(guide.contains(line), "{line}");
    }
}
