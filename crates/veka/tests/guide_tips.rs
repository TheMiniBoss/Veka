//! The Rust example of the site's guide "Bulles d'aide" builds, and the guide shows it as written here.
#![cfg(feature = "app")]

use veka::prelude::*;

#[allow(dead_code)]
fn main_of_the_guide() {
    App::new()
        .app_id("com.example.photos")
        .window("Photos", || {
            let favorites = Tip::new("favorites", "Vos favoris")
                .message("Marquez une photo pour la retrouver.")
                .image("star")
                .after_event("photo.opened", 3);
            let done = favorites.clone();
            VStack![
                TipView(favorites),
                Button("Ouvrir une photo", || Tips::donate("photo.opened")),
                Button("Ajouter aux favoris", move || {
                    done.invalidate(TipInvalidationReason::ActionPerformed)
                }),
                Button("Partager", || {}).popover_tip(Tip::new("share", "Partagez vos photos")),
            ]
        })
        .run()
        .unwrap();
}

#[test]
fn the_guide_shows_this_example() {
    let guide = include_str!("../../../site/content/fr/docs/guides/tips.md").replace("\r\n", "\n");
    let rust = include_str!("guide_tips.rs").replace("\r\n", "\n");
    let start = rust.find("        .app_id(").unwrap();
    let end = rust.find("        .unwrap();").unwrap();
    assert!(guide.contains(&rust[start..end]));
    assert!(guide.contains("veka_popover_tip("));
}
