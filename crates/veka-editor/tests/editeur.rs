use std::ffi::OsString;
use std::path::PathBuf;

use veka::lang::Program;
use veka_editor::{EDITOR_VIEW, EDITOR_VK, SIZE, launch_args};

#[test]
fn l_editeur_embarque_se_charge_sans_erreur() {
    let p = Program::new(EDITOR_VK);
    let errors: Vec<_> = p.errors().into_iter().filter(|d| d.is_error()).collect();
    assert!(errors.is_empty(), "{errors:?}");
    assert!(EDITOR_VK.contains(&format!("view {EDITOR_VIEW}")));
}

#[test]
fn les_arguments_sont_les_fichiers_a_ouvrir() {
    let args = ["-psn_0_12345", "C:\\Projets\\MonApp\\MonApp.veka", "--verbose"].map(OsString::from);
    assert_eq!(
        launch_args(args),
        vec![PathBuf::from("C:\\Projets\\MonApp\\MonApp.veka")]
    );
    assert!(launch_args(Vec::<OsString>::new()).is_empty());
}

/// The editor in each update state: no error when evaluating or drawing.
#[test]
fn the_update_banner_shows_without_errors() {
    use std::rc::Rc;
    use veka::lang::{System, Val};
    use veka::ui::prelude::*;
    use veka_editor::update::{Release, Status, Updater, Version};

    struct Host(Updater);
    impl System for Host {
        fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
            if name == "launchFiles" {
                return Some(Ok(Val::from(Vec::<Val>::new())));
            }
            self.0.call(name, args)
        }
    }

    let release = Release {
        version: Version::parse("0.1.0", Some("261207.3")).unwrap(),
        stable: false,
        asset_name: "VekaSetup-0.1.0-261207.3-x64.exe".into(),
        asset_size: 0,
        asset_url: "https://example/VekaSetup.exe".into(),
        sums_url: None,
        tag: "v0.1.0-261207.3".into(),
        page: String::new(),
    };
    let updater = Updater::new(|| {});
    let p = Program::new(EDITOR_VK);
    p.set_system(Rc::new(Host(updater.clone())));
    let mut s = Surface::new(p.view(EDITOR_VIEW));
    s.resize(Size::new(1280.0, 780.0), 1.0);
    let mut texts_per_state = Vec::new();
    for status in [
        Status::Idle,
        Status::Dev,
        Status::Checking,
        Status::UpToDate,
        Status::Available(release.clone()),
        Status::Downloading(release.clone()),
        Status::Error("no network".into()),
    ] {
        updater.set(status.clone());
        p.set_model(p.model());
        let texts = s
            .frame()
            .commands
            .iter()
            .filter(|c| matches!(c, veka::graphics::DrawCommand::Glyphs(_)))
            .count();
        assert_eq!(Program::take_runtime_error(), None, "{status:?}");
        texts_per_state.push(texts);
    }
    // The banner (text, and a button when a version is available) only shows for an available or
    // downloading version, or an error.
    let [none, dev, checking, up_to_date, available, downloading, error] = texts_per_state[..] else {
        unreachable!()
    };
    assert_eq!((dev, checking, up_to_date), (none, none, none));
    assert!(available >= none + 2, "{texts_per_state:?}");
    assert!(downloading > none && error > none, "{texts_per_state:?}");
}

/// Exercise both the welcome screen and an open workspace at the supported widths.
#[test]
fn the_smallest_window_cuts_nothing() {
    use std::{cell::RefCell, rc::Rc};
    use veka::ui::prelude::*;
    use veka_editor::MIN_SIZE;
    use veka_project::{Layout, Project};

    let name = format!("Layout{}", std::process::id());
    let project = Project::create(&std::env::temp_dir(), &name, Layout::Folder).unwrap();
    let files = Rc::new(RefCell::new(Vec::new()));
    let p = Program::new(EDITOR_VK);
    p.set_system(Rc::new(
        veka_system::FsSystem::new().with_launch_files(files.clone()),
    ));
    let mut s = Surface::new(p.view(EDITOR_VIEW));
    for open in [false, true] {
        if open {
            files
                .borrow_mut()
                .push(project.manifest_path().to_string_lossy().into_owned());
            p.set_model(p.model());
        }
        for width in [SIZE.0, 1000.0, MIN_SIZE.0] {
            let compact = width == MIN_SIZE.0;
            s.set_system_appearance(
                if compact {
                    ColorScheme::Dark
                } else {
                    ColorScheme::Light
                },
                None,
            );
            s.set_reduce_motion(compact);
            s.set_reduce_transparency(compact);
            s.resize(Size::new(width, MIN_SIZE.1), 1.0);
            s.frame();
            s.frame();
            assert_eq!(Program::take_runtime_error(), None);
            let texts = s.texts();
            let rects = s.rects_of("Text");
            let mut required = vec!["New project…", "Open…"];
            if open {
                // The open file in its tab, and the buttons of the toolbar and of the navigator (icons, named
                // to screen readers).
                required = vec!["App.vk"];
                let elements = named(&s);
                // Stop comes with Run (see `stop_comes_with_run_and_goes_back_into_it` in `design_editor.rs`).
                for label in [
                    "Navigator",
                    "Run",
                    "Files",
                    "Outline",
                    "Symbols",
                    "Search",
                    "Issues",
                    "Add",
                    "Library",
                    "Design",
                    "Side by side",
                    "Code",
                    "Inspector",
                ] {
                    let visible = elements.iter().any(|e| {
                        e.0 == label
                            && e.1.width() > 0.
                            && e.1.x() >= 0.
                            && e.1.max_x() <= width
                            && e.1.y() >= 0.
                            && e.1.max_y() <= MIN_SIZE.1
                    });
                    assert!(visible, "{label} at {width}: {:?}", elements);
                }
            } else {
                required.push("No project open");
                assert!(s.rects_of("TextEditorFrame").is_empty());
            }
            for label in required {
                let visible = texts.iter().zip(&rects).any(|(t, r)| {
                    t == label
                        && r.x() >= 0.
                        && r.max_x() <= width
                        && r.y() >= 0.
                        && r.max_y() <= MIN_SIZE.1
                        && r.height() > 0.
                        && (label == "No project open" || r.height() < 24.)
                });
                assert!(
                    visible,
                    "{label} at {width}: {:?}",
                    texts.iter().zip(&rects).collect::<Vec<_>>()
                );
            }
        }
    }
    std::fs::remove_dir_all(project.root()).unwrap();
}

/// A drag from a button of the window's bars presses the button: its region keeps the pointer, so that
/// neither Windows nor macOS takes it to move the window.
#[test]
fn the_buttons_of_the_bars_keep_the_pointer() {
    use std::{cell::RefCell, rc::Rc};
    use veka::ui::{RegionKind, prelude::*};
    use veka_project::{Layout, Project};

    let name = format!("Bars{}", std::process::id());
    let project = Project::create(&std::env::temp_dir(), &name, Layout::Folder).unwrap();
    let manifest = project.manifest_path().to_string_lossy().into_owned();
    let files = Rc::new(RefCell::new(vec![manifest]));
    let p = Program::new(EDITOR_VK);
    p.set_system(Rc::new(veka_system::FsSystem::new().with_launch_files(files)));
    let mut s = Surface::new(p.view(EDITOR_VIEW));
    s.resize(Size::new(SIZE.0, SIZE.1), 1.0);
    s.frame();
    s.frame();
    let kind = |p: Point| {
        let over = s.regions().iter().rev().find(|r| r.rect.contains(p));
        over.map(|r| r.kind)
    };
    let elements = named(&s);
    for label in ["Navigator", "Run", "Library", "Design", "Inspector"] {
        let button = elements.iter().find(|e| e.0 == label);
        let center = button.unwrap().1.center();
        assert_eq!(kind(center), Some(RegionKind::Client), "{label}");
    }
    assert!(s.regions().iter().any(|r| r.kind == RegionKind::Drag));
}

/// View > Language > Français turns the whole menu bar to French, the standard menus included.
#[test]
fn the_menu_bar_follows_the_editor_s_language() {
    use std::{cell::RefCell, rc::Rc};
    use veka::foundation::menu::MenuItem;
    use veka::ui::prelude::*;
    use veka_project::{Layout, Project};

    fn line(items: &[MenuItem], wanted: &str) -> Option<u32> {
        items.iter().find_map(|item| match item {
            MenuItem::Action { id, title, .. } if title == wanted => Some(*id),
            MenuItem::Submenu { items, .. } => line(items, wanted),
            _ => None,
        })
    }

    veka_editor::load_strings();
    veka::ui::set_system_locale(Locale::new("en-US"));
    let name = format!("Menus{}", std::process::id());
    let project = Project::create(&std::env::temp_dir(), &name, Layout::Folder).unwrap();
    let manifest = project.manifest_path().to_string_lossy().into_owned();
    let files = Rc::new(RefCell::new(vec![manifest]));
    let p = Program::new(EDITOR_VK);
    p.set_system(Rc::new(veka_system::FsSystem::new().with_launch_files(files)));
    let mut s = Surface::new(p.view(EDITOR_VIEW));
    s.resize(Size::new(SIZE.0, SIZE.1), 1.0);
    s.frame();
    s.frame();
    // What the editor holds stays through the change: here, the navigator hidden.
    let bar = s.menu_bar_for(true);
    let hide = bar.menus.iter().find_map(|m| line(&m.items, "Hide navigator"));
    s.perform_menu_item(hide.unwrap_or_else(|| panic!("{}", bar.to_json())));
    s.frame();
    s.frame();
    let bar = s.menu_bar_for(true);
    let french = bar.menus.iter().find_map(|m| line(&m.items, "Français"));
    s.perform_menu_item(french.unwrap_or_else(|| panic!("{}", bar.to_json())));
    s.frame();
    s.frame();
    let bar = s.menu_bar_for(true);
    let titles: Vec<&str> = bar.menus.iter().map(|m| m.title.as_str()).collect();
    for title in ["Fichier", "Édition", "Présentation", "Produit", "Fenêtre"] {
        assert!(titles.contains(&title), "{title} in {titles:?}");
    }
    assert!(bar.menus.iter().any(|m| line(&m.items, "Fermer").is_some()));
    // The texts the views work out follow too: in the window, and in the menu titles.
    let texts = s.texts();
    for text in ["Enregistré", "Cet ordinateur · Fenêtre", "Projet ouvert : "] {
        assert!(texts.iter().any(|t| t.contains(text)), "{text} in {texts:?}");
    }
    for title in ["Afficher le navigateur", "Masquer la zone de débogage"] {
        let shown = bar.menus.iter().any(|m| line(&m.items, title).is_some());
        assert!(shown, "{title} in {}", bar.to_json());
    }
}

/// A project without a `Ressources/` folder opens like any other, at launch or while the editor runs.
#[test]
fn a_project_without_a_resources_folder_opens() {
    use std::{cell::RefCell, rc::Rc};
    use veka::ui::prelude::*;
    use veka_project::{Layout, Project};

    let name = format!("Bare{}", std::process::id());
    let project = Project::create(&std::env::temp_dir(), &name, Layout::Folder).unwrap();
    std::fs::remove_dir_all(project.root().join("Ressources")).unwrap();
    let manifest = project.manifest_path().to_string_lossy().into_owned();
    for at_launch in [true, false] {
        let first = at_launch.then(|| manifest.clone());
        let files = Rc::new(RefCell::new(first.into_iter().collect::<Vec<_>>()));
        let p = Program::new(EDITOR_VK);
        p.set_system(Rc::new(
            veka_system::FsSystem::new().with_launch_files(files.clone()),
        ));
        let mut s = Surface::new(p.view(EDITOR_VIEW));
        s.resize(Size::new(SIZE.0, SIZE.1), 1.0);
        s.frame();
        if !at_launch {
            files.borrow_mut().push(manifest.clone());
            p.set_model(p.model());
        }
        s.frame();
        s.frame();
        assert_eq!(Program::take_runtime_error(), None, "at launch: {at_launch}");
        let texts = s.texts();
        let opened = format!("Opened project: {name}");
        assert!(texts.contains(&opened), "at launch: {at_launch}: {texts:?}");
    }
    std::fs::remove_dir_all(project.root()).unwrap();
}

/// Resizing the editor window keeps what the previewed app holds; Run starts it again, and so does
/// showing another file.
#[test]
fn resizing_the_window_keeps_the_state_of_the_preview() {
    use std::{cell::RefCell, rc::Rc};
    use veka::ui::{InputEvent, PointerButton, prelude::*};
    use veka_project::{Layout, Project};

    let name = format!("Resize{}", std::process::id());
    let project = Project::create(&std::env::temp_dir(), &name, Layout::Folder).unwrap();
    let app = "view App {\n    @State var count = 0\n    Button(\"Counted \\(count)\") { count += 1 }\n}\n";
    let entry = project.resolve(&project.manifest.entree);
    std::fs::write(&entry, app).unwrap();
    // Two copies with the same view and state names.
    std::fs::write(entry.with_file_name("Copy.vk"), app).unwrap();
    std::fs::write(entry.with_file_name("Other.vk"), app).unwrap();
    let files = Rc::new(RefCell::new(vec![
        project.manifest_path().to_string_lossy().into_owned(),
    ]));
    let p = Program::new(EDITOR_VK);
    p.set_system(Rc::new(veka_system::FsSystem::new().with_launch_files(files)));
    let mut s = Surface::new(p.view(EDITOR_VIEW));
    s.resize(Size::new(SIZE.0, SIZE.1), 1.0);
    let settle = |s: &mut Surface| {
        for _ in 0..3 {
            s.frame();
        }
    };
    settle(&mut s);
    let click_at = |s: &mut Surface, position: Point| {
        s.handle(InputEvent::PointerDown {
            position,
            button: PointerButton::Primary,
        });
        s.handle(InputEvent::PointerUp {
            position,
            button: PointerButton::Primary,
        });
        settle(s);
    };
    let click = |s: &mut Surface, text: &str| {
        let texts = s.texts();
        let at = texts
            .iter()
            .position(|t| t == text)
            .unwrap_or_else(|| panic!("{text} in {texts:?}"));
        let position = s.rects_of("Text")[at].center();
        click_at(s, position);
    };
    let press = |s: &mut Surface, key: char, modifiers: Modifiers| {
        for pressed in [true, false] {
            s.handle(InputEvent::Key {
                key: KeyEquivalent::Character(key),
                modifiers,
                pressed,
                repeat: false,
            });
        }
        settle(s);
    };
    let counted = |s: &Surface| -> Vec<String> {
        s.texts()
            .into_iter()
            .filter(|t| t.starts_with("Counted"))
            .collect()
    };
    click(&mut s, "Live");
    click(&mut s, "Counted 0");
    assert_eq!(counted(&s), ["Counted 1"]);
    for size in [
        (1000.0, 700.0),
        (SIZE.0, SIZE.1),
        (900.0, 640.0),
        (SIZE.0, SIZE.1),
    ] {
        s.resize(Size::new(size.0, size.1), 1.0);
        settle(&mut s);
        assert_eq!(counted(&s), ["Counted 1"], "resized to {size:?}");
    }
    // The layout changes around the canvas: each panel hidden then shown, the code closed then opened.
    for (what, keys) in [
        (
            "navigator",
            [('0', Modifiers::COMMAND), ('0', Modifiers::COMMAND)],
        ),
        (
            "design mode",
            [('1', Modifiers::COMMAND), ('2', Modifiers::COMMAND)],
        ),
        ("debug area", [('y', Modifiers::COMMAND | Modifiers::SHIFT); 2]),
    ] {
        for (key, modifiers) in keys {
            press(&mut s, key, modifiers);
            assert_eq!(counted(&s), ["Counted 1"], "{what}");
        }
    }
    for label in ["Inspector", "Inspector"] {
        let rect = s
            .accessibility_elements()
            .iter()
            .find(|e| e.label.as_deref() == Some(label))
            .map(|e| e.rect)
            .unwrap_or_else(|| panic!("{label}"));
        click_at(&mut s, rect.center());
        assert_eq!(counted(&s), ["Counted 1"], "{label}");
    }
    // A code that stops reading for a moment: the canvas shows a banner above the preview.
    let editor = s.rects_of("TextEditorFrame")[0];
    click_at(&mut s, editor.center());
    s.handle(InputEvent::Char('}'));
    settle(&mut s);
    assert!(
        s.texts().iter().any(|t| t.starts_with("The code has an error")),
        "{:?}",
        s.texts()
    );
    assert_eq!(counted(&s), ["Counted 1"], "broken code");
    press(&mut s, 'z', Modifiers::COMMAND);
    assert!(
        !s.texts().iter().any(|t| t.starts_with("The code has an error")),
        "{:?}",
        s.texts()
    );
    assert_eq!(counted(&s), ["Counted 1"], "fixed code");
    press(&mut s, 'r', Modifiers::COMMAND);
    assert_eq!(counted(&s), ["Counted 0"], "Run starts the app again");
    click(&mut s, "Counted 0");
    for file in ["Copy.vk", "Other.vk"] {
        click(&mut s, file);
        assert_eq!(counted(&s), ["Counted 0"], "{file} starts fresh");
        click(&mut s, "Counted 0");
    }
    std::fs::remove_dir_all(project.root()).unwrap();
}

/// The elements a screen reader names, and where they are: the choices of a picker too, an icon alone included.
fn named(s: &veka::ui::prelude::Surface) -> Vec<(String, veka::ui::prelude::Rect)> {
    let nodes = s.accessibility_update().nodes;
    let named = nodes.iter().filter_map(|(_, n)| {
        let (label, b) = (n.label()?, n.bounds()?);
        let (w, h) = ((b.x1 - b.x0) as f32, (b.y1 - b.y0) as f32);
        let rect = veka::ui::prelude::Rect::new(b.x0 as f32, b.y0 as f32, w, h);
        Some((label.to_string(), rect))
    });
    named.collect()
}
