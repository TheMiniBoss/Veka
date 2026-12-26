//! The page of Icon Creator, without a window.

use std::fs;
use std::path::{Path, PathBuf};

use veka::foundation::Instant;
use veka::graphics::{BackdropEffect, DrawCommand};
use veka::prelude::*;
use veka::ui::{InputEvent, Locale, PointerButton, Surface, clear_string_catalogs, set_system_locale};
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

/// [`snapshot`] for a page as it is: without resizing it, nor another frame.
fn snapshot_at(s: &mut Surface, name: &str) {
    let Some(dir) = std::env::var_os("VEKA_DUMP_DIR") else {
        return;
    };
    let gpu = veka_render_wgpu::Gpu::headless().unwrap();
    let (width, height) = (s.size().width as u32, s.size().height as u32);
    let frame = veka_render::FrameInfo {
        width,
        height,
        scale: 1.0,
    };
    let picture = veka_icon::Picture {
        width,
        height,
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
        "Color",
        "Size",
        "More options",
        "Use this icon",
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
    for expected in [
        "Fond",
        "Couleur",
        "Taille",
        "Plus d’options",
        "Utiliser cette icône",
    ] {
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

/// Clicks the first text `text` shown by the page, and lets it settle.
fn click(s: &mut Surface, text: &str) {
    let texts = s.texts();
    let rect = texts
        .iter()
        .zip(s.rects_of("Text"))
        .find(|(t, r)| *t == text && r.width() > 0.0)
        .unwrap_or_else(|| panic!("{text} in {texts:?}"))
        .1;
    press(s, rect.center());
}

fn press(s: &mut Surface, position: Point) {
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
    click(&mut s, "Use this icon");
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

/// Runs the animations to their end; `seconds` is the clock of the page, which it moves on.
fn settle(s: &mut Surface, seconds: &mut f64) {
    for _ in 0..120 {
        *seconds += 1.0 / 60.0;
        s.frame_at(Instant::from_nanos((*seconds * 1e9) as u64));
    }
}

/// The shapes of the layer toolbar, from left to right: the group's matter under the list of the panel.
/// It is the first drawn there; a menu button draws its own over it.
fn toolbar(s: &Surface) -> Vec<Rect> {
    let group = s.draw_list().commands.iter().find_map(|c| match c {
        DrawCommand::Backdrop {
            shape,
            rect,
            effect: BackdropEffect::Material(m),
        } if rect.center().x > 740.0 && rect.y() > 60.0 && rect.height() < 60.0 => {
            Some(m.shapes_or(*shape, *rect).to_vec())
        }
        _ => None,
    });
    let mut shapes: Vec<Rect> = group.into_iter().flatten().map(|s| s.rect).collect();
    shapes.sort_by(|a, b| a.x().total_cmp(&b.x()));
    shapes
}

#[test]
fn the_layer_actions_grow_out_of_the_add_button() {
    let p = project("toolbar");
    veka_icon::open_project(p.document_path()).unwrap();
    clear_string_catalogs();
    veka_icon::load_strings();
    set_system_locale(Locale::new("en-US"));
    let mut s = Surface::new(veka_icon::page(Vec::new()));
    s.resize(Size::new(1040.0, 680.0), 1.0);
    let mut clock = 10.0;
    settle(&mut s, &mut clock);
    snapshot_at(&mut s, "icon-toolbar");
    // A new icon's star is selected: the add button, the two ordering actions made one, and the trash.
    let shapes = toolbar(&s);
    assert_eq!(shapes.len(), 3, "{shapes:?}");
    assert!(
        shapes[1].width() > shapes[2].width() * 1.5,
        "one shape for the pair: {shapes:?}"
    );
    let labels: Vec<String> = s
        .accessibility_elements()
        .into_iter()
        .filter(|e| e.rect.center().x > 740.0)
        .filter_map(|e| e.label)
        .collect();
    for expected in ["Add layer", "Bring forward", "Send backward", "Delete layer"] {
        assert!(labels.iter().any(|l| l == expected), "{expected}: {labels:?}");
    }
    // The background has no layer to act on.
    click(&mut s, "Background");
    settle(&mut s, &mut clock);
    assert_eq!(toolbar(&s).len(), 1, "{:?}", toolbar(&s));
    // Selecting the layer again, on the page's own clock: the actions come out of the add button.
    let star = s
        .texts()
        .iter()
        .zip(s.rects_of("Text"))
        .find(|(t, r)| *t == "star.fill" && r.width() > 0.0)
        .unwrap()
        .1
        .center();
    s.handle(InputEvent::PointerMoved { position: star });
    s.handle(InputEvent::PointerDown {
        position: star,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position: star,
        button: PointerButton::Primary,
    });
    for _ in 0..4 {
        clock += 1.0 / 60.0;
        s.frame_at(Instant::from_nanos((clock * 1e9) as u64));
    }
    let coming = toolbar(&s);
    settle(&mut s, &mut clock);
    let come = toolbar(&s);
    assert!(
        coming.iter().map(|r| r.x() + r.width()).fold(0.0, f32::max) < come[2].x() + come[2].width() - 4.0,
        "on their way: {coming:?}, then {come:?}"
    );
    let trash = come[2].center();
    press(&mut s, trash);
    settle(&mut s, &mut clock);
    assert!(!s.texts().iter().any(|t| t == "star.fill"), "{:?}", s.texts());
    assert_eq!(toolbar(&s).len(), 1);
}

#[test]
fn each_button_of_the_layer_toolbar_answers_over_the_whole_of_its_shape() {
    let p = project("toolbar-hits");
    clear_string_catalogs();
    veka_icon::load_strings();
    set_system_locale(Locale::new("en-US"));
    let saved = || veka_icon::Icon::load(&p.resolve(veka_icon::ICON_FILE)).unwrap();
    let order = || {
        saved()
            .layers
            .iter()
            .map(|l| l.source.clone())
            .collect::<Vec<_>>()
    };
    // The page with two layers, the lower one ("star.fill") or the upper one ("bolt.fill") selected.
    let page = |selected: &str| {
        let icon = veka_icon::Icon {
            layers: vec![
                veka_icon::Layer::symbol("star.fill"),
                veka_icon::Layer::symbol("bolt.fill"),
            ],
            ..Default::default()
        };
        icon.save(&p.resolve(veka_icon::ICON_FILE)).unwrap();
        veka_icon::open_project(p.document_path()).unwrap();
        let mut s = Surface::new(veka_icon::page(Vec::new()));
        s.resize(Size::new(1040.0, 680.0), 1.0);
        let mut clock = 0.0;
        settle(&mut s, &mut clock);
        click(&mut s, selected);
        settle(&mut s, &mut clock);
        let shapes = toolbar(&s);
        assert_eq!(shapes.len(), 3, "{shapes:?}");
        (s, shapes, clock)
    };
    // Its center and just inside each of its sides.
    let points = |r: Rect| {
        let c = r.center();
        [
            c,
            Point::new(r.x() + 2.0, c.y),
            Point::new(r.x() + r.width() - 2.0, c.y),
            Point::new(c.x, r.y() + 2.0),
            Point::new(c.x, r.y() + r.height() - 2.0),
        ]
    };
    let half = |r: Rect, second: bool| {
        let w = r.width() / 2.0;
        Rect::new(r.x() + if second { w } else { 0.0 }, r.y(), w, r.height())
    };
    let try_all = |selected: &str, button: &dyn Fn(&[Rect]) -> Rect, expected: &[&str]| {
        for n in 0..5 {
            let (mut s, shapes, mut clock) = page(selected);
            let at = points(button(&shapes))[n];
            press(&mut s, at);
            settle(&mut s, &mut clock);
            assert_eq!(order(), expected, "point {n} at {at:?} of {:?}", button(&shapes));
        }
    };
    // Bring forward, send backward, delete.
    try_all("star.fill", &|r| half(r[1], false), &["bolt.fill", "star.fill"]);
    try_all("bolt.fill", &|r| half(r[1], true), &["bolt.fill", "star.fill"]);
    try_all("star.fill", &|r| r[2], &["bolt.fill"]);
    // The add button opens its menu and changes nothing.
    for n in 0..5 {
        let (mut s, shapes, mut clock) = page("star.fill");
        let at = points(shapes[0])[n];
        press(&mut s, at);
        settle(&mut s, &mut clock);
        assert_eq!(order(), ["star.fill", "bolt.fill"], "point {n} at {at:?}");
        let open = s
            .texts()
            .iter()
            .zip(s.rects_of("Text"))
            .any(|(t, r)| *t == "Symbol" && r.width() > 0.0);
        assert!(open, "point {n} at {at:?} of {:?}", shapes[0]);
    }
}

#[test]
fn abstract_waves_are_chosen_for_a_layer_and_for_the_background() {
    let p = project("waves");
    veka_icon::open_project(p.document_path()).unwrap();
    clear_string_catalogs();
    veka_icon::load_strings();
    set_system_locale(Locale::new("en-US"));
    let mut s = Surface::new(veka_icon::page(Vec::new()));
    s.resize(Size::new(1040.0, 680.0), 1.0);
    let mut clock = 10.0;
    settle(&mut s, &mut clock);
    let saved = || veka_icon::Icon::load(&p.resolve(veka_icon::ICON_FILE)).unwrap();
    // The layer's material, chosen in its menu, with the settings used less often.
    click(&mut s, "More options");
    settle(&mut s, &mut clock);
    click(&mut s, "Liquid Glass");
    settle(&mut s, &mut clock);
    click(&mut s, "Abstract Waves");
    settle(&mut s, &mut clock);
    let layer = saved().layers.remove(0);
    assert!(layer.waves && !layer.glass, "{layer:?}");
    // Their look, and a color of one's own.
    for setting in ["Colors", "Wave size", "Relief", "Highlights", "Variation"] {
        assert!(
            s.texts().iter().any(|t| t == setting),
            "{setting}: {:?}",
            s.texts()
        );
    }
    assert!(!s.texts().iter().any(|t| t == "Waves color"), "{:?}", s.texts());
    click(&mut s, "Veka");
    settle(&mut s, &mut clock);
    click(&mut s, "Custom");
    settle(&mut s, &mut clock);
    assert_eq!(
        saved().layers[0].waves_style.colors,
        veka_icon::WavesColors::Custom
    );
    assert!(s.texts().iter().any(|t| t == "Waves color"), "{:?}", s.texts());
    snapshot_at(&mut s, "icon-waves-layer");
    click(&mut s, "Background");
    settle(&mut s, &mut clock);
    assert!(!saved().background.waves);
    assert!(!s.texts().iter().any(|t| t == "Wave size"), "{:?}", s.texts());
    click(&mut s, "Abstract Waves");
    settle(&mut s, &mut clock);
    snapshot_at(&mut s, "icon-waves");
    assert!(saved().background.waves);
    assert!(s.texts().iter().any(|t| t == "Wave size"), "{:?}", s.texts());
    // In French.
    clear_string_catalogs();
    veka_icon::load_strings();
    set_system_locale(Locale::new("fr-FR"));
    let mut fr = Surface::new(veka_icon::page(Vec::new()));
    fr.resize(Size::new(1040.0, 680.0), 1.0);
    fr.frame();
    click(&mut fr, "star.fill");
    settle(&mut fr, &mut clock);
    click(&mut fr, "Plus d’options");
    settle(&mut fr, &mut clock);
    snapshot_at(&mut fr, "icon-waves-fr");
    for setting in [
        "Couleurs",
        "Personnalisées",
        "Couleur des vagues",
        "Taille des vagues",
        "Relief",
        "Reflets",
        "Variation",
    ] {
        assert!(
            fr.texts().iter().any(|t| t == setting),
            "{setting}: {:?}",
            fr.texts()
        );
    }
}

#[test]
fn the_add_menu_adds_a_symbol_even_with_a_symbol_layer_selected() {
    let p = project("picker");
    clear_string_catalogs();
    veka_icon::load_strings();
    set_system_locale(Locale::new("en-US"));
    let layers = || {
        veka_icon::Icon::load(&p.resolve(veka_icon::ICON_FILE))
            .unwrap()
            .layers
            .into_iter()
            .map(|l| l.source)
            .collect::<Vec<_>>()
    };
    let icon = veka_icon::Icon {
        layers: vec![veka_icon::Layer::symbol("bolt.fill")],
        ..Default::default()
    };
    icon.save(&p.resolve(veka_icon::ICON_FILE)).unwrap();
    veka_icon::open_project(p.document_path()).unwrap();
    let mut s = Surface::new(veka_icon::page(Vec::new()));
    s.resize(Size::new(1040.0, 680.0), 1.0);
    let mut clock = 0.0;
    settle(&mut s, &mut clock);
    // Picks the symbol `name` in the grid of the picker.
    let pick = |s: &mut Surface, clock: &mut f64, name: &str| {
        let cell = s
            .accessibility_elements()
            .into_iter()
            .find(|e| e.label.as_deref() == Some(name) && e.rect.width() > 0.0)
            .unwrap_or_else(|| panic!("no cell {name}"));
        press(s, cell.rect.center());
        settle(s, clock);
    };
    let found = veka::symbols::search("");
    let (first, second) = (found[0].name.clone(), found[1].name.clone());

    click(&mut s, "bolt.fill");
    settle(&mut s, &mut clock);
    let add = toolbar(&s)[0].center();
    press(&mut s, add);
    settle(&mut s, &mut clock);
    click(&mut s, "Symbol");
    settle(&mut s, &mut clock);
    pick(&mut s, &mut clock, &first);
    assert_eq!(layers(), ["bolt.fill", &first]);

    // "Change symbol…" still gives the symbol to the selected layer.
    click(&mut s, "Change symbol…");
    settle(&mut s, &mut clock);
    pick(&mut s, &mut clock, &second);
    assert_eq!(layers(), ["bolt.fill", &second]);
}

/// The smallest window of the hub: nothing of the page is cut, and the inspector keeps its margins, in both
/// languages (the longest names of the materials are French).
#[test]
fn the_page_fits_the_smallest_window() {
    let p = project("small");
    veka_icon::open_project(p.document_path()).unwrap();
    clear_string_catalogs();
    veka_icon::load_strings();
    for (lang, button) in [("en-US", "Use this icon"), ("fr-FR", "Utiliser cette icône")] {
        set_system_locale(Locale::new(lang));
        let mut s = Surface::new(veka_icon::page(Vec::new()));
        s.resize(Size::new(760.0, 480.0), 1.0);
        s.frame();
        s.frame();
        snapshot_at(&mut s, &format!("icon-small-{lang}"));
        let [inspector] = s.rects_of("Panel")[..] else {
            panic!("one panel")
        };
        let inside =
            |r: &Rect| r.x() >= 0.0 && r.max_x() <= inspector.x() && r.y() >= 0.0 && r.max_y() <= 480.0;
        let texts = s.texts();
        let rects = s.rects_of("Text");
        for name in ["macOS", "Windows", "64", "32", "16"] {
            let shown = texts
                .iter()
                .zip(&rects)
                .any(|(t, r)| t == name && r.width() > 0.0 && inside(r));
            assert!(shown, "{lang}: {name}");
        }
        // The one main action, over the panel.
        assert!(
            texts.iter().zip(&rects).any(|(t, r)| t == button
                && r.width() > 0.0
                && r.max_y() <= inspector.y()
                && r.max_x() <= 760.0),
            "{lang}: {button}"
        );
        // The two large previews, whole and side by side.
        let mut large = s.rects_of("Image");
        large.retain(|r| r.width() > 64.0 && inside(r));
        assert!(large.len() >= 2, "{lang}: {large:?}");
        let sliders = s.rects_of("Slider");
        let rows: Vec<_> = sliders.iter().filter(|r| r.width() > 150.0).collect();
        assert!(!rows.is_empty(), "{sliders:?}");
        for r in rows {
            assert!(
                r.x() >= inspector.x() + 12.0 && r.max_x() <= inspector.max_x() - 12.0 + 0.01,
                "{lang}: {r:?} in {inspector:?}"
            );
        }
    }
}

/// Every number has a field for its exact value, and the background any angle.
#[test]
fn any_value_is_typed() {
    let p = project("typed");
    veka_icon::open_project(p.document_path()).unwrap();
    clear_string_catalogs();
    veka_icon::load_strings();
    set_system_locale(Locale::new("en-US"));
    let mut s = Surface::new(veka_icon::page(Vec::new()));
    s.resize(Size::new(1040.0, 1200.0), 1.0);
    let mut clock = 10.0;
    settle(&mut s, &mut clock);
    let type_in = |s: &mut Surface, clock: &mut f64, label: &str, text: &str| {
        // The field, over its slider.
        let field = s
            .accessibility_elements()
            .into_iter()
            .find(|e| {
                e.label.as_deref() == Some(label)
                    && (e.rect.width() - veka_symbols_view::controls::FIELD).abs() < 1.0
            })
            .unwrap_or_else(|| panic!("no field {label}"));
        press(s, field.rect.center());
        settle(s, clock);
        s.handle(InputEvent::Key {
            key: veka::foundation::Key::Character('a'),
            modifiers: veka::foundation::Modifiers::COMMAND,
            pressed: true,
            repeat: false,
        });
        for c in text.chars() {
            s.handle(InputEvent::Char(c));
            settle(s, clock);
        }
    };
    let saved = || veka_icon::Icon::load(&p.resolve(veka_icon::ICON_FILE)).unwrap();
    type_in(&mut s, &mut clock, "Size", "73.5");
    assert!((saved().layers[0].size - 0.735).abs() < 1e-4);
    click(&mut s, "More options");
    settle(&mut s, &mut clock);
    type_in(&mut s, &mut clock, "Rotation", "-12");
    assert_eq!(saved().layers[0].rotation, -12.0);
    type_in(&mut s, &mut clock, "Weight", "250");
    assert_eq!(saved().layers[0].weight, 250);
    snapshot_at(&mut s, "icon-typed");
    click(&mut s, "Background");
    settle(&mut s, &mut clock);
    type_in(&mut s, &mut clock, "Angle", "45");
    assert_eq!(saved().background.angle, 45.0);
    snapshot_at(&mut s, "icon-angle");
}
