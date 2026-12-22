//! The Rust example of the site's guide "Images distantes" builds, and the guide shows it as written here.
#![cfg(feature = "app")]

use veka::prelude::*;

#[allow(dead_code)]
fn main_of_the_guide() {
    App::new()
        .window("Avatars", || {
            VStack![
                // L'image à sa taille, une roue en attendant.
                AsyncImage("https://example.com/logo@2x.png").scale(2.0),
                // Ajustée dans 120 points, un carré gris en attendant, en fondu à l'arrivée.
                AsyncImage("https://example.com/photo.jpg")
                    .content(|image| image.resizable().scaled_to_fit())
                    .placeholder(RoundedRectangle(8.0).fill(Color::rgb(0.85, 0.85, 0.85)))
                    .animation(Animation::default())
                    .into_element()
                    .frame(120, 120),
                // Chaque phase à la main.
                AsyncImage("https://example.com/avatar.png").phases(|phase| match phase {
                    AsyncImagePhase::Empty => ProgressView(),
                    AsyncImagePhase::Success(image) => image.clone().resizable().frame(48, 48),
                    AsyncImagePhase::Failure(error) => Text(format!("Indisponible : {error}")),
                }),
            ]
        })
        .run()
        .unwrap();
}

#[test]
fn the_guide_shows_this_example() {
    let guide = include_str!("../../../site/content/fr/docs/guides/remote-images.md").replace("\r\n", "\n");
    let rust = include_str!("guide_remote_images.rs").replace("\r\n", "\n");
    let start = rust.find("        .window(").unwrap();
    let end = rust.find("        .unwrap();").unwrap();
    assert!(guide.contains(&rust[start..end]));
    assert!(guide.contains("veka_async_image_phases(\"https://example.com/avatar.png\""));
}
