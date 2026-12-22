//! The Rust example of the site's guide "Groupes de contrôles et fichiers" builds, and the guide shows it
//! as written here.
#![cfg(feature = "app")]

use veka::prelude::*;
use veka::ui::ContentType;

#[allow(dead_code)]
fn main_of_the_guide() {
    App::new()
        .window("Images", || {
            let importing = State::new(false);
            let exporting = State::new(false);
            let names = State::new(Vec::<String>::new());
            VStack![
                ControlGroup(vec![
                    Button("Open…", move || importing.set(true)),
                    Button("Export…", move || exporting.set(true)),
                ]),
                Text(format!("{} images", names.get().len())),
            ]
            .file_importer(
                importing,
                vec![ContentType::new("PNG", &["png"])],
                true,
                move |r| {
                    if let Ok(paths) = r {
                        names.set(paths.iter().map(|p| p.display().to_string()).collect());
                    }
                },
            )
            .file_exporter_bytes(
                exporting,
                move || Ok(names.get().join("\n").into_bytes()),
                ContentType::new("Text", &["txt"]),
                "images.txt",
                |_| {},
            )
            .padding(20)
        })
        .run()
        .unwrap();
}

#[test]
fn the_guide_shows_this_example() {
    let guide = include_str!("../../../site/content/fr/docs/guides/control-groups-and-files.md")
        .replace("\r\n", "\n");
    let rust = include_str!("guide_control_groups.rs").replace("\r\n", "\n");
    let start = rust.find("        .window(").unwrap();
    let end = rust.find("        .unwrap();").unwrap();
    assert!(guide.contains(&rust[start..end]));
    assert!(guide.contains("veka_file_importer(group, importing, types, 1, true, opened, NULL);"));
}
