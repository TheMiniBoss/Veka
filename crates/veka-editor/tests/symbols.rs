//! Veka Symbols inside the editor: the symbols of the Library and the Symbols page.

use std::{cell::RefCell, fs, path::PathBuf, rc::Rc};
use veka::lang::{Program, System, Val};
use veka::ui::{Element, InputEvent, PointerButton, prelude::*};
use veka_editor::{EDITOR_VIEW, EDITOR_VK, symbols};
use veka_project::{Layout, Project};

/// The file functions, then the editor's symbols, as `VekaEditor` chains them.
struct Editor {
    files: veka_system::FsSystem,
}

impl System for Editor {
    fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
        symbols::editor_call(name, args).or_else(|| self.files.call(name, args))
    }

    fn view_in(
        &self,
        name: &str,
        _args: &[(Option<String>, Val)],
        _children: Vec<Element>,
        _source_dir: Option<&std::path::Path>,
    ) -> Option<Result<Element, String>> {
        symbols::editor_view(name)
    }
}

fn editor(launch: Vec<String>) -> Surface {
    let program = Program::new(EDITOR_VK);
    program.set_system(Rc::new(Editor {
        files: veka_system::FsSystem::new().with_launch_files(Rc::new(RefCell::new(launch))),
    }));
    let mut s = Surface::new(program.view(EDITOR_VIEW));
    s.resize(Size::new(1280., 780.), 1.);
    frames(&mut s);
    s
}

/// A project that opens in Design mode on `src`.
fn design_project(tag: &str, src: &str) -> (Project, PathBuf, Surface) {
    let name = format!("veka-editor-symbols-{tag}-{}", std::process::id());
    let project = Project::create(&std::env::temp_dir(), &name, Layout::Folder).unwrap();
    let file = project.resolve(&project.manifest.entree);
    fs::write(&file, src).unwrap();
    fs::write(project.root().join(".veka-editor"), "design\n").unwrap();
    let s = editor(vec![project.manifest_path().to_string_lossy().into_owned()]);
    (project, file, s)
}

const SCREEN: &str = "view App {\n    VStack {\n        Text(\"first\")\n    }\n}\n";

fn frames(s: &mut Surface) {
    s.frame();
    s.frame();
    assert_eq!(Program::take_runtime_error(), None);
}

fn click(s: &mut Surface, rect: Rect) {
    let position = rect.center();
    s.handle(InputEvent::PointerMoved { position });
    s.handle(InputEvent::PointerDown {
        position,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position,
        button: PointerButton::Primary,
    });
    frames(s);
}

/// Where `label` is on screen, the first time it is drawn after the text `after` (the closed menus have
/// their texts too, with no size or above the window).
fn text_rect(s: &Surface, label: &str, after: Option<&str>) -> Rect {
    let texts = s.texts();
    let from = after.map_or(0, |a| {
        texts
            .iter()
            .position(|t| t == a)
            .unwrap_or_else(|| panic!("{a} in {texts:?}"))
    });
    texts
        .iter()
        .zip(s.rects_of("Text"))
        .skip(from)
        .find(|(t, r)| *t == label && r.width() > 0.0 && r.origin.y >= 0.0)
        .map(|(_, r)| r)
        .unwrap_or_else(|| panic!("{label} in {texts:?}"))
}

/// Clicks the text `label` where it shows, or the button named `label` to screen readers (the toolbar's icons
/// have no text).
fn click_label(s: &mut Surface, label: &str) {
    let text = s
        .texts()
        .iter()
        .zip(s.rects_of("Text"))
        .find(|(t, r)| *t == label && r.width() > 0.0 && r.origin.x >= 0.0 && r.origin.y >= 0.0)
        .map(|(_, r)| r);
    // What a screen reader finds, an icon alone included.
    let named = |choice: bool| {
        let nodes = s.accessibility_update().nodes;
        let (_, node) = nodes.iter().find(|(_, n)| {
            n.label() == Some(label) && (!choice || format!("{:?}", n.role()) == "RadioButton")
        })?;
        let b = node.bounds()?;
        let (w, h) = ((b.x1 - b.x0) as f32, (b.y1 - b.y0) as f32);
        Some(Rect::new(b.x0 as f32, b.y0 as f32, w, h))
    };
    // The choices of a picker first: its closed menu has their texts too.
    let rect = named(true)
        .or(text)
        .or_else(|| named(false))
        .unwrap_or_else(|| panic!("{label} in {:?}", s.texts()));
    click(s, rect);
}

/// The first field past the navigator (whose filter comes first).
fn field(s: &Surface) -> Rect {
    s.rects_of("TextField")
        .into_iter()
        .find(|r| r.origin.x > 300.0 && r.width() > 100.0)
        .unwrap_or_else(|| panic!("{:?}", s.rects_of("TextField")))
}

/// The search of the Symbols page: the widest field of the window.
fn page_search(s: &Surface) -> Rect {
    s.rects_of("TextField")
        .into_iter()
        .filter(|r| r.x() >= 0.0 && r.y() >= 0.0)
        .max_by(|a, b| a.width().total_cmp(&b.width()))
        .expect("a search field")
}

/// Opens the settings used less often on the Symbols page, in a window high enough for them all, and clicks
/// `label` there.
fn click_in_more_options(s: &mut Surface, label: &str) {
    let size = s.size();
    s.resize(Size::new(size.width, 1800.0), 1.0);
    frames(s);
    click_label(s, "Plus d’options");
    // Its button stays on one line.
    let button = text_rect(s, label, None);
    assert!(button.height() < 30.0, "{button:?}");
    click_label(s, label);
    s.resize(size, 1.0);
    frames(s);
}

fn shows(s: &Surface, label: &str) -> bool {
    s.texts().iter().any(|t| t == label)
}

fn type_text(s: &mut Surface, text: &str) {
    for c in text.chars() {
        s.handle(InputEvent::Char(c));
        s.frame();
    }
    frames(s);
}

fn command(s: &mut Surface, key: char) {
    for pressed in [true, false] {
        s.handle(InputEvent::Key {
            key: KeyEquivalent::Character(key),
            modifiers: Modifiers::COMMAND,
            pressed,
            repeat: false,
        });
    }
    frames(s);
}

#[test]
fn the_library_inserts_a_symbol() {
    let (project, file, mut s) = design_project("insert", SCREEN);
    click_label(&mut s, "Library");
    click_label(&mut s, "See all views and symbols");
    // The menus have a Symbols item too: the Library's segment comes after its "Show" label.
    let segment = text_rect(&s, "Symbols", Some("Show"));
    click(&mut s, segment);
    let search = field(&s);
    click(&mut s, search);
    type_text(&mut s, "bell");
    click_label(&mut s, "bell");
    command(&mut s, 's');
    let saved = fs::read_to_string(&file).unwrap();
    assert!(
        saved.contains("        Text(\"first\")\n        Image(systemName: \"bell\")\n    }"),
        "{saved}"
    );
    fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn the_symbols_page_opens_in_the_window_and_keeps_its_search() {
    let (project, file, mut s) = design_project("page", SCREEN);
    let on_canvas = text_rect(&s, "first", None);
    command(&mut s, '4');
    assert!(
        shows(&s, "My Symbols") && shows(&s, "Import SVG…"),
        "{:?}",
        s.texts()
    );
    // The page covers the canvas and its panels, which don't answer until it closes.
    click(&mut s, on_canvas);
    let panels = s.texts().iter().filter(|t| *t == "More options").count();
    assert_eq!(panels, 1, "the page's only: {:?}", s.texts());
    let search = page_search(&s);
    click(&mut s, search);
    type_text(&mut s, "wifi");
    let count = s.texts().into_iter().find(|t| t.ends_with(" symbols")).unwrap();
    click_label(&mut s, "Close Symbols");
    assert!(!shows(&s, "My Symbols"), "{:?}", s.texts());
    command(&mut s, '4');
    assert!(shows(&s, &count), "{count} in {:?}", s.texts());
    click_label(&mut s, "Close Symbols");
    command(&mut s, 's');
    assert_eq!(fs::read_to_string(&file).unwrap(), SCREEN);
    fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn the_symbols_page_opens_without_a_project() {
    let mut s = editor(Vec::new());
    let title = text_rect(&s, "Tools", None);
    click(&mut s, title);
    click_label(&mut s, "Symbols");
    assert!(shows(&s, "My Symbols"), "{:?}", s.texts());
    assert!(!shows(&s, "No project open"));
    click_label(&mut s, "Close Symbols");
    assert!(shows(&s, "No project open"), "{:?}", s.texts());
}

#[test]
fn an_edit_can_still_be_undone_after_the_symbols_page() {
    let (project, file, mut s) = design_project("undo", SCREEN);
    click_label(&mut s, "first");
    command(&mut s, 'd');
    command(&mut s, 's');
    assert_ne!(fs::read_to_string(&file).unwrap(), SCREEN);
    command(&mut s, '4');
    click_label(&mut s, "Close Symbols");
    // Back on the canvas, where Undo is the document's.
    click_label(&mut s, "first");
    command(&mut s, 'z');
    command(&mut s, 's');
    assert_eq!(fs::read_to_string(&file).unwrap(), SCREEN);
    fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn typing_on_the_symbols_page_leaves_the_code_alone() {
    let (project, file, mut s) = design_project("typing", SCREEN);
    click_label(&mut s, "Code");
    let code = s.rects_of("TextEditorFrame")[0];
    click(&mut s, code);
    command(&mut s, '4');
    type_text(&mut s, "Z");
    command(&mut s, 'z');
    click_label(&mut s, "Close Symbols");
    command(&mut s, 's');
    assert_eq!(fs::read_to_string(&file).unwrap(), SCREEN);
    fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn the_symbols_page_speaks_french_with_the_editor() {
    veka_editor::load_strings();
    veka::ui::UserDefaults::standard().set("editorLanguage", &"fr".to_string());
    let mut s = editor(Vec::new());
    let tools = text_rect(&s, "Outils", None);
    click(&mut s, tools);
    click_label(&mut s, "Symboles");
    for expected in [
        "Fermer les symboles",
        "Mes symboles",
        "Animaux",
        "Importer un SVG…",
        "Copier le nom",
        "Copier le code",
        "Taille",
        "Plus d’options",
    ] {
        assert!(shows(&s, expected), "{expected} in {:?}", s.texts());
    }
    assert!(
        s.texts().iter().any(|t| t.ends_with(" symboles")),
        "{:?}",
        s.texts()
    );
    // Names of symbols stay as they are.
    assert!(shows(&s, "star"));
    // The layer editor too.
    click_in_more_options(&mut s, "Régler les animations");
    for expected in ["Calques", "Rôle", "OK"] {
        assert!(shows(&s, expected), "{expected} in {:?}", s.texts());
    }
}

#[test]
fn keys_on_the_symbols_page_leave_the_selected_view_alone() {
    let (project, file, mut s) = design_project("keys", SCREEN);
    click_label(&mut s, "first");
    command(&mut s, '4');
    // Delete first: Command-D then Delete would leave the file as it was.
    for pressed in [true, false] {
        s.handle(InputEvent::Key {
            key: KeyEquivalent::Backspace,
            modifiers: Modifiers::NONE,
            pressed,
            repeat: false,
        });
    }
    command(&mut s, 'd');
    click_label(&mut s, "Close Symbols");
    command(&mut s, 's');
    assert_eq!(fs::read_to_string(&file).unwrap(), SCREEN);
    fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn a_long_symbol_name_stays_inside_the_library() {
    let (project, _, mut s) = design_project("rows", SCREEN);
    click_label(&mut s, "Library");
    click_label(&mut s, "See all views and symbols");
    let segment = text_rect(&s, "Symbols", Some("Show"));
    click(&mut s, segment);
    let column = field(&s);
    click(&mut s, column);
    type_text(&mut s, "point.topleft");
    let name = "point.topleft.down.to.point.bottomright.curvepath";
    let text = text_rect(&s, name, Some("Show"));
    assert!(
        text.origin.x + text.width() <= column.origin.x + column.width() + 1.0,
        "{text:?} runs past {column:?}"
    );
    // Its icon is on the same line, at the left of the column.
    let icon = s
        .rects_of("SystemImage")
        .into_iter()
        .find(|r| {
            // The navigator has icons further left, on the same height.
            let beside = r.origin.x < text.origin.x && r.origin.x > column.origin.x - 100.0;
            beside && (r.center().y - text.center().y).abs() < 8.0
        })
        .expect("the icon of the row");
    assert!(
        icon.origin.x >= column.origin.x - 1.0,
        "{icon:?} is left of {column:?}"
    );
    fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn the_symbols_page_counts_and_finds_nothing_in_french() {
    veka_editor::load_strings();
    veka::ui::UserDefaults::standard().set("editorLanguage", &"fr".to_string());
    let (project, _, mut s) = design_project("french", SCREEN);
    command(&mut s, '4');
    let search = page_search(&s);
    click(&mut s, search);
    type_text(&mut s, "point.topleft.down");
    assert!(shows(&s, "1 symbole"), "{:?}", s.texts());
    type_text(&mut s, "zzz");
    assert!(
        shows(&s, "Aucun résultat pour « point.topleft.downzzz »"),
        "{:?}",
        s.texts()
    );
    fs::remove_dir_all(project.root()).unwrap();
}

/// The panels of the Symbols page, left to right (the editor's own are under the page).
fn side_panels(s: &Surface, count: usize) -> Vec<veka::foundation::Rect> {
    let mut panels: Vec<_> = s
        .rects_of("Panel")
        .into_iter()
        .filter(|r| r.width() > 150.0 && r.width() < 400.0 && r.height() > 300.0)
        .collect();
    // The page is drawn after the editor: its panels come last.
    let page = panels.split_off(panels.len().saturating_sub(count));
    assert_eq!(page.len(), count, "{page:?}");
    page
}

/// The Symbols page in French, at the window's default size, where the words are longer.
fn french_symbols_page(tag: &str) -> (Project, Surface) {
    veka_editor::load_strings();
    veka::ui::UserDefaults::standard().set("editorLanguage", &"fr".to_string());
    let (project, _file, mut s) = design_project(tag, SCREEN);
    command(&mut s, '4');
    (project, s)
}

#[test]
fn the_header_of_the_symbols_page_stays_between_its_panes() {
    let (project, s) = french_symbols_page("header");
    let (left, right) = (0.0, side_panels(&s, 1)[0].x());
    let search = page_search(&s);
    assert!(
        search.origin.x >= left && search.max_x() <= right,
        "{search:?} in {left}..{right}"
    );
    // On one line.
    let import = text_rect(&s, "Importer un SVG…", None);
    assert!(
        import.max_x() <= right && import.height() < 30.0,
        "{import:?} in {left}..{right}"
    );
    std::fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn the_layer_editor_is_whole_beside_the_inspector() {
    let (project, mut s) = french_symbols_page("layers");
    // Where the page starts: the left of its search.
    let left = page_search(&s).x();
    click_in_more_options(&mut s, "Régler les animations");
    let right = side_panels(&s, 1)[0].x();
    for label in [
        "Animations de star",
        "Rétablir",
        "Enregistrer",
        "Exporter en SVG…",
        "Exporter le modèle…",
        "OK",
        "Rôle",
        "Principale",
    ] {
        let r = text_rect(
            &s,
            label,
            (label != "Animations de star").then_some("Animations de star"),
        );
        assert!(
            r.origin.x >= left && r.max_x() <= right && r.height() < 30.0,
            "{label}: {r:?} outside {left}..{right}"
        );
    }
    std::fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn a_custom_symbol_and_its_layers_speak_french() {
    let symbol = veka::symbols::parse_vkglyph(
        "glyph \"test.stroked\" {\n  layer \"ring\" { style .stroke role .secondary\n    path \"M4 4 L20 20\" }\n}\n",
    )
    .unwrap()
    .remove(0);
    veka::symbols::register_symbol(symbol).unwrap();
    let (project, mut s) = french_symbols_page("stroked");
    let search = page_search(&s);
    click(&mut s, search);
    type_text(&mut s, "test.stroke");
    click_label(&mut s, "test.stroked");
    click_in_more_options(&mut s, "Modifier les calques");
    for expected in [
        "trait · secondaire",
        "Suit la graisse par l'épaisseur de son trait",
    ] {
        assert!(shows(&s, expected), "{expected} in {:?}", s.texts());
    }
    veka::symbols::unregister_symbol("test.stroked");
    std::fs::remove_dir_all(project.root()).unwrap();
}

/// A double-click in the search field selects its word and keeps the focus: what is typed replaces it.
#[test]
fn a_double_click_in_the_symbols_search_keeps_the_focus() {
    let (project, _, mut s) = design_project("double-click", SCREEN);
    command(&mut s, '4');
    let search = page_search(&s);
    click(&mut s, search);
    type_text(&mut s, "wifi");
    let at = Rect::new(search.x() + 20.0, search.y(), 4.0, search.height());
    click(&mut s, at);
    click(&mut s, at);
    type_text(&mut s, "bell");
    assert!(shows(&s, "bell"), "{:?}", s.texts());
    assert!(!shows(&s, "wifi"), "{:?}", s.texts());
    fs::remove_dir_all(project.root()).unwrap();
}
