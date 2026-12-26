//! The confirmations of the Symbols page speak the editor's language. One test: the user library
//! (`VEKA_LIBRARY`) is set for the whole process.

use std::{cell::RefCell, rc::Rc};
use veka::lang::{Program, System, Val};
use veka::ui::{Element, InputEvent, PointerButton, prelude::*};
use veka_editor::{EDITOR_VIEW, EDITOR_VK, symbols};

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

fn frames(s: &mut Surface) {
    s.frame();
    s.frame();
    assert_eq!(Program::take_runtime_error(), None);
}

/// Where each `label` is on screen (the closed menus have their texts too, with no size or outside).
fn on_screen(s: &Surface, label: &str) -> Vec<Rect> {
    s.texts()
        .iter()
        .zip(s.rects_of("Text"))
        .filter(|(t, r)| *t == label && r.width() > 0.0 && r.origin.x >= 0.0 && r.origin.y >= 0.0)
        .map(|(_, r)| r)
        .collect()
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

fn click_label(s: &mut Surface, label: &str) {
    let rect = *on_screen(s, label)
        .first()
        .unwrap_or_else(|| panic!("{label} in {:?}", s.texts()));
    click(s, rect);
}

#[test]
fn the_confirmations_of_the_symbols_page_speak_french() {
    let library = std::env::temp_dir().join(format!("veka-editor-messages-{}", std::process::id()));
    // SAFETY: this test binary has this test only, so nothing else reads the environment meanwhile.
    unsafe { std::env::set_var("VEKA_LIBRARY", &library) };
    veka_editor::load_strings();
    veka::ui::UserDefaults::standard().set("editorLanguage", &"fr".to_string());

    let program = Program::new(EDITOR_VK);
    program.set_system(Rc::new(Editor {
        files: veka_system::FsSystem::new().with_launch_files(Rc::new(RefCell::new(Vec::new()))),
    }));
    let mut s = Surface::new(program.view(EDITOR_VIEW));
    // Tall enough for the whole layer editor, without scrolling.
    s.resize(Size::new(1280., 1600.), 1.);
    frames(&mut s);

    click_label(&mut s, "Outils");
    click_label(&mut s, "Symboles");
    click_label(&mut s, "Plus d’options");
    click_label(&mut s, "Régler les animations");
    click_label(&mut s, "Découpe (en une seule couleur)");
    // The layer editor's own button, on the line of its Revert button.
    let revert = on_screen(&s, "Rétablir")[0];
    let save = on_screen(&s, "Enregistrer")
        .into_iter()
        .find(|r| (r.center().y - revert.center().y).abs() < 2.0)
        .expect("the Save button");
    click(&mut s, save);
    // Seen beside the Save button at the default window size, with the layer editor still open.
    s.resize(Size::new(1280., 780.), 1.);
    frames(&mut s);
    let inspector = s
        .rects_of("Panel")
        .into_iter()
        .filter(|r| r.width() < 400.0 && r.height() > 300.0)
        .map(|r| r.origin.x)
        .fold(0.0, f32::max);
    let message = on_screen(&s, "Enregistré : star.settings.vkglyph");
    assert!(
        message
            .iter()
            .any(|r| r.max_x() <= inspector && r.max_y() <= 780.0),
        "{message:?} beside {inspector} in {:?}",
        s.texts()
    );
    std::fs::remove_dir_all(library).unwrap();
}
