//! The page of Icon Creator, without a window.

use std::fs;
use std::path::{Path, PathBuf};

use veka::prelude::*;
use veka::ui::{Locale, Surface, clear_string_catalogs, set_system_locale};
use veka_project::{Layout, Project};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("veka-icon-page-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn project(name: &str) -> Project {
    Project::create(&folder(name), "Meteo", Layout::Folder).unwrap()
}

/// The texts of the page. With `VEKA_DUMP_DIR` set, writes it there as `name.png`, to check it by eye.
fn texts(name: &str, locale: &str) -> Vec<String> {
    clear_string_catalogs();
    veka_icon::load_strings();
    set_system_locale(Locale::new(locale));
    let mut s = Surface::new(veka_icon::page(Vec::new()));
    s.resize(Size::new(1040.0, 680.0), 1.0);
    s.frame();
    s.frame();
    snapshot(&mut s, name);
    s.texts()
}

fn snapshot(s: &mut Surface, name: &str) {
    let Some(dir) = std::env::var_os("VEKA_DUMP_DIR") else {
        return;
    };
    s.resize(Size::new(1040.0, 680.0), 2.0);
    s.frame();
    s.frame();
    let gpu = veka_render_wgpu::Gpu::headless().unwrap();
    let frame = veka_render::FrameInfo {
        width: 2080,
        height: 1360,
        scale: 2.0,
    };
    let picture = veka_icon::Picture {
        width: 2080,
        height: 1360,
        rgba: veka_render_wgpu::render_to_rgba(&gpu, s.draw_list(), frame),
    };
    fs::write(
        Path::new(&dir).join(format!("{name}.png")),
        veka_icon::png_file(&picture),
    )
    .unwrap();
}

#[test]
fn with_no_project_the_page_asks_for_one() {
    let shown = texts("icon-empty", "en-US");
    for expected in ["No project", "Open…"] {
        assert!(shown.iter().any(|t| t == expected), "{expected}: {shown:?}");
    }
}

#[test]
fn an_opened_project_shows_its_layers_and_writes_nothing_yet() {
    let p = project("open");
    veka_icon::open_project(p.document_path()).unwrap();
    let shown = texts("icon-project", "en-US");
    for expected in [
        "Meteo",
        "Background",
        "star.fill",
        "Liquid Glass",
        "Update icon files",
    ] {
        assert!(shown.iter().any(|t| t == expected), "{expected}: {shown:?}");
    }
    assert!(!p.resolve(veka_icon::ICON_FILE).exists());
}

#[test]
fn the_page_is_in_french_on_a_french_system() {
    let p = project("french");
    veka_icon::open_project(p.document_path()).unwrap();
    let shown = texts("icon-french", "fr-FR");
    for expected in ["Fond", "Verre (Liquid Glass)", "Mettre à jour les icônes"] {
        assert!(shown.iter().any(|t| t == expected), "{expected}: {shown:?}");
    }
}

#[test]
fn a_saved_icon_opens_again_and_a_broken_one_is_left_alone() {
    let p = project("saved");
    let file = p.resolve(veka_icon::ICON_FILE);
    let icon = veka_icon::Icon {
        layers: vec![veka_icon::Layer::symbol("bolt.fill")],
        ..Default::default()
    };
    icon.save(&file).unwrap();
    veka_icon::open_project(p.document_path()).unwrap();
    assert!(texts("icon-saved", "en-US").iter().any(|t| t == "bolt.fill"));
    fs::write(&file, "not toml [").unwrap();
    let e = veka_icon::open_project(p.document_path()).unwrap_err();
    assert!(e.contains("AppIcon.vkicon"), "{e}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "not toml [");
}

#[test]
fn a_file_added_to_the_icon_is_copied_into_its_assets() {
    let p = project("assets");
    let source = folder("assets-from");
    let assets = p.resolve(veka_icon::ASSETS_DIR);
    let add = |text: &str| {
        let file = source.join("logo.svg");
        fs::write(&file, text).unwrap();
        veka_icon::add_asset(&assets, &file).unwrap()
    };
    assert_eq!(add("<svg/>"), "logo.svg");
    // The same file again is the same asset; another of the same name gets a number.
    assert_eq!(add("<svg/>"), "logo.svg");
    assert_eq!(add("<svg></svg>"), "logo-2.svg");
    assert_eq!(fs::read_to_string(assets.join("logo.svg")).unwrap(), "<svg/>");
}

/// Clicks the first text `text` of the page, and lets it settle.
fn click(s: &mut Surface, text: &str) {
    use veka::ui::{InputEvent, PointerButton};
    let texts = s.texts();
    let i = texts
        .iter()
        .position(|t| t == text)
        .unwrap_or_else(|| panic!("{text} in {texts:?}"));
    let position = s.rects_of("Text")[i].center();
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerMoved { position });
    s.handle(InputEvent::PointerDown { position, button });
    s.handle(InputEvent::PointerUp { position, button });
    s.frame();
    s.frame();
}

#[test]
fn updating_the_icons_asks_before_replacing_the_project_s_own() {
    let mut p = project("replace");
    p.manifest.icone = Some("Ressources/Logo.png".into());
    p.save().unwrap();
    // A background alone needs no graphics device to be written: this runs everywhere.
    veka_icon::Icon::default()
        .save(&p.resolve(veka_icon::ICON_FILE))
        .unwrap();
    veka_icon::open_project(p.document_path()).unwrap();
    veka_icon::load_strings();
    set_system_locale(Locale::new("en-US"));
    let mut s = Surface::new(veka_icon::page(Vec::new()));
    s.resize(Size::new(1040.0, 680.0), 1.0);
    s.frame();
    click(&mut s, "Update icon files");
    snapshot(&mut s, "icon-replace");
    let asked = s.texts();
    assert!(
        asked.iter().any(|t| t == "Replace the project's icon?"),
        "{asked:?}"
    );
    assert!(
        asked.iter().any(|t| t.contains("Ressources/Logo.png")),
        "{asked:?}"
    );
    assert!(!p.resolve(veka_icon::PNG_FILE).exists());
    click(&mut s, "Replace");
    assert!(p.resolve(veka_icon::PNG_FILE).exists());
    assert!(p.resolve(veka_icon::ICON_FILE).exists());
    let saved = Project::open(p.document_path()).unwrap();
    assert_eq!(saved.manifest.icone.as_deref(), Some(veka_icon::PNG_FILE));
    assert!(s.texts().iter().any(|t| t == "The project's icon is up to date."));
}
