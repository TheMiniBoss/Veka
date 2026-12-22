//! The Rust example of the site's guide "Défilement avancé" builds, and the guide shows it as written here.
#![cfg(feature = "app")]

use veka::prelude::*;

#[allow(dead_code)]
fn main_of_the_guide() {
    App::new()
        .window("Photos", || {
            let current = State::new(Some(0i64));
            let cards = (0..12i64)
                .map(|i| {
                    RoundedRectangle(12.0)
                        .container_relative_frame(ScrollAxes::HORIZONTAL, 3, 1, 8.0)
                        .scroll_transition(|effect, phase| {
                            effect
                                .opacity(1.0 - phase.value.abs() * 0.6)
                                .scale_effect(1.0 - phase.value.abs() * 0.2)
                        })
                        .id(i)
                })
                .collect();
            VStack![
                Text(format!("Photo {}", current.get().unwrap_or(0) + 1)),
                ScrollView![.horizontal; stack(Axis::Horizontal, Some(8.0), cards).scroll_target_layout()]
                    .scroll_target_behavior(ScrollTargetBehavior::ViewAligned)
                    .scroll_position(current)
                    .content_margins(Insets {
                        top: 0.0,
                        leading: 16.0,
                        bottom: 0.0,
                        trailing: 16.0,
                    })
                    .frame_height(160),
            ]
        })
        .run()
        .unwrap();
}

#[test]
fn the_guide_shows_this_example() {
    let guide =
        include_str!("../../../site/content/fr/docs/guides/advanced-scrolling.md").replace("\r\n", "\n");
    let rust = include_str!("guide_advanced_scrolling.rs").replace("\r\n", "\n");
    let start = rust.find("        .window(").unwrap();
    let end = rust.find("        .unwrap();").unwrap();
    assert!(guide.contains(&rust[start..end]));
    assert!(guide.contains("veka_scroll_transition(card, 0, fade, NULL)"));
}
