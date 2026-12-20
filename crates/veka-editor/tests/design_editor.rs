use std::{cell::RefCell, fs, rc::Rc};
use veka::lang::Program;
use veka::ui::{InputEvent, PointerButton, prelude::*};
use veka_editor::{EDITOR_VIEW, EDITOR_VK};
use veka_project::{Layout, Project};

fn click(surface: &mut Surface, rect: Rect) {
    let position = rect.center();
    surface.handle(InputEvent::PointerDown {
        position,
        button: PointerButton::Primary,
    });
    surface.handle(InputEvent::PointerUp {
        position,
        button: PointerButton::Primary,
    });
    surface.frame();
    surface.frame();
    assert_eq!(Program::take_runtime_error(), None);
}

fn click_label(surface: &mut Surface, label: &str) {
    let texts = surface.texts();
    let i = texts
        .iter()
        .position(|t| t == label)
        .unwrap_or_else(|| panic!("{label} in {texts:?}"));
    let rect = surface.rects_of("Text")[i];
    click(surface, rect);
}

#[test]
fn create_and_find_a_source_without_losing_edits() {
    let name = format!("SourceTest{}", std::process::id());
    let project = Project::create(&std::env::temp_dir(), &name, Layout::Folder).unwrap();
    let file = project.resolve(&project.manifest.entree);
    let original = fs::read_to_string(&file).unwrap();
    let files = Rc::new(RefCell::new(vec![
        project.manifest_path().to_string_lossy().into_owned(),
    ]));
    let program = Program::new(EDITOR_VK);
    program.set_system(Rc::new(veka_system::FsSystem::new().with_launch_files(files)));
    let mut s = Surface::new(program.view(EDITOR_VIEW));
    s.resize(Size::new(1280., 780.), 1.);
    s.frame();
    s.frame();
    let editor = s.rects_of("TextEditorFrame")[0];
    click(&mut s, editor);
    s.handle(InputEvent::Char('Z'));
    s.frame();
    assert!(s.texts().iter().any(|t| t == "Unsaved changes"));
    let name_field = s.rects_of("TextField")[1];
    click(&mut s, name_field);
    for c in "Details".chars() {
        s.handle(InputEvent::Char(c));
        s.frame();
    }
    click_label(&mut s, "Add file");
    let saved = fs::read_to_string(&file).unwrap();
    assert_ne!(saved, original);
    assert!(saved.contains('Z'));
    assert!(file.with_file_name("Details.vk").is_file());
    click_label(&mut s, "Delete file…");
    assert!(s.texts().iter().any(|t| t.contains("permanently deletes")));
    for key in [KeyEquivalent::Enter, KeyEquivalent::Escape] {
        for pressed in [true, false] {
            s.handle(InputEvent::Key {
                key,
                modifiers: Modifiers::NONE,
                pressed,
                repeat: false,
            });
        }
        s.frame();
        s.frame();
        assert!(file.with_file_name("Details.vk").is_file());
    }
    for pressed in [true, false] {
        s.handle(InputEvent::Key {
            key: KeyEquivalent::Character('f'),
            modifiers: Modifiers::COMMAND,
            pressed,
            repeat: false,
        });
        s.frame();
    }
    for c in "APP".chars() {
        s.handle(InputEvent::Char(c));
        s.frame();
    }
    click_label(&mut s, "App.vk");
    assert!(s.texts().iter().any(|t| t == "Opened App.vk"));
    click_label(&mut s, "Clear search");
    assert!(s.texts().iter().any(|t| t == "Details.vk"));
    fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn fix_changes_the_buffer_only() {
    let name = format!("veka-design-editor-{}", std::process::id());
    let project = Project::create(&std::env::temp_dir(), &name, Layout::Folder).unwrap();
    let file = project.resolve(&project.manifest.entree);
    let src = "view App { Text(\"café\").padding(12) }";
    fs::write(&file, src).unwrap();
    let files = Rc::new(RefCell::new(vec![
        project.manifest_path().to_string_lossy().into_owned(),
    ]));
    let program = Program::new(EDITOR_VK);
    program.set_system(Rc::new(veka_system::FsSystem::new().with_launch_files(files)));
    let mut s = Surface::new(program.view(EDITOR_VIEW));
    s.resize(Size::new(1280., 780.), 1.);
    s.frame();
    s.frame();
    assert_eq!(Program::take_runtime_error(), None);
    let underlined = |surface: &Surface| {
        let yellow = surface.environment().color(&Token::Yellow.into());
        surface.draw_list().commands.iter().any(|cmd|{
 matches!(cmd,veka::graphics::DrawCommand::FillShape{shape:Shape::Rectangle,rect,paint:Paint::Solid(c)} if *c==yellow && rect.height()==2. && rect.width()>0.)
 })
    };
    assert!(underlined(&s));
    let texts = s.texts();
    let i = texts
        .iter()
        .position(|t| t == "Use .medium")
        .unwrap_or_else(|| panic!("{texts:?}"));
    let position = s.rects_of("Text")[i].center();
    s.handle(InputEvent::PointerDown {
        position,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position,
        button: PointerButton::Primary,
    });
    s.frame();
    s.frame();
    assert_eq!(Program::take_runtime_error(), None);
    assert!(
        !s.texts().iter().any(|t| t.contains("VG-SPACING-01")),
        "{:?}",
        s.texts()
    );
    assert!(!underlined(&s));
    assert_eq!(fs::read_to_string(&file).unwrap(), src);
    fs::remove_dir_all(project.root()).unwrap();
}

fn press(s: &mut Surface, key: KeyEquivalent, modifiers: Modifiers) {
    for pressed in [true, false] {
        s.handle(InputEvent::Key {
            key,
            modifiers,
            pressed,
            repeat: false,
        });
    }
    s.frame();
    s.frame();
    assert_eq!(Program::take_runtime_error(), None);
}

/// Opens a project whose remembered mode is Design, on `src`.
fn design_project(tag: &str, src: &str) -> (Project, std::path::PathBuf, Surface) {
    let name = format!("veka-design-mode-{tag}-{}", std::process::id());
    let project = Project::create(&std::env::temp_dir(), &name, Layout::Folder).unwrap();
    let file = project.resolve(&project.manifest.entree);
    fs::write(&file, src).unwrap();
    fs::write(project.root().join(".veka-editor"), "design\n").unwrap();
    let files = Rc::new(RefCell::new(vec![
        project.manifest_path().to_string_lossy().into_owned(),
    ]));
    let program = Program::new(EDITOR_VK);
    program.set_system(Rc::new(veka_system::FsSystem::new().with_launch_files(files)));
    let mut s = Surface::new(program.view(EDITOR_VIEW));
    s.resize(Size::new(1280., 780.), 1.);
    s.frame();
    s.frame();
    assert_eq!(Program::take_runtime_error(), None);
    (project, file, s)
}

/// The code is on screen (Design mode keeps an unseen editor for its undo history).
fn code_shown(s: &Surface) -> bool {
    s.rects_of("TextEditorFrame").iter().any(|r| r.width() > 0.0)
}

#[test]
fn design_mode_undoes_the_canvas_edits() {
    let src = "view App {\n    VStack {\n        Text(\"first\")\n        Text(\"second\")\n    }\n}\n";
    let (project, file, mut s) = design_project("undo", src);
    click_label(&mut s, "first");
    press(&mut s, KeyEquivalent::Character('d'), Modifiers::COMMAND);
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    assert_eq!(
        fs::read_to_string(&file)
            .unwrap()
            .matches("Text(\"first\")")
            .count(),
        2
    );
    // Command-Z takes the duplicate back, Command-Shift-Z brings it again.
    press(&mut s, KeyEquivalent::Character('z'), Modifiers::COMMAND);
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    assert_eq!(fs::read_to_string(&file).unwrap(), src);
    press(
        &mut s,
        KeyEquivalent::Character('z'),
        Modifiers::COMMAND | Modifiers::SHIFT,
    );
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    assert_eq!(
        fs::read_to_string(&file)
            .unwrap()
            .matches("Text(\"first\")")
            .count(),
        2
    );
    fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn design_mode_edits_the_view_picked_on_the_canvas() {
    let src = "view App {\n    VStack {\n        Text(\"first\")\n        Text(\"second\")\n    }\n}\n";
    let (project, file, mut s) = design_project("edit", src);
    // Design: the canvas without the code.
    assert!(!code_shown(&s));
    assert!(s.texts().iter().any(|t| t == "Click a view to select it"));
    // A click on the canvas selects the view; Command-D duplicates it.
    click_label(&mut s, "first");
    assert!(s.texts().iter().any(|t| t == "Text"), "{:?}", s.texts());
    press(&mut s, KeyEquivalent::Character('d'), Modifiers::COMMAND);
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert_eq!(saved.matches("Text(\"first\")").count(), 2, "{saved}");
    // Command-Down moves the copy below "second"; Delete removes it.
    press(&mut s, KeyEquivalent::ArrowDown, Modifiers::COMMAND);
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert!(
        saved.contains("Text(\"first\")\n        Text(\"second\")\n        Text(\"first\")"),
        "{saved}"
    );
    press(&mut s, KeyEquivalent::Backspace, Modifiers::NONE);
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    assert_eq!(fs::read_to_string(&file).unwrap(), src);
    // Escape selects the parent of the selected view.
    click_label(&mut s, "second");
    press(&mut s, KeyEquivalent::Escape, Modifiers::NONE);
    assert!(s.texts().iter().any(|t| t == "VStack"), "{:?}", s.texts());
    // Command-3 shows the code again, and the mode is remembered for the project.
    press(&mut s, KeyEquivalent::Character('3'), Modifiers::COMMAND);
    assert!(code_shown(&s));
    assert_eq!(
        fs::read_to_string(project.root().join(".veka-editor")).unwrap(),
        "code\n"
    );
    fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn design_mode_stops_while_the_code_has_an_error() {
    let (project, _, mut s) = design_project(
        "error",
        "view App {\n    VStack {\n        Text(\"a\"\n    }\n}\n",
    );
    let banner = s
        .texts()
        .into_iter()
        .find(|t| t.starts_with("The code has an error on line"))
        .unwrap_or_else(|| panic!("{:?}", s.texts()));
    assert!(banner.contains("line 4") || banner.contains("line 3"), "{banner}");
    // Show in code: Side by side, with the code.
    click_label(&mut s, "Show in code");
    assert!(!s.rects_of("TextEditorFrame").is_empty());
    fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn the_preview_shows_the_app_in_its_window() {
    let src = "window Main(title: \"Window title\", width: 500, height: 300) {\n    App()\n}\n\nview App {\n    Text(\"inside\")\n}\n";
    let (project, _, s) = design_project("window", src);
    let texts = s.texts();
    assert!(texts.iter().any(|t| t == "Window title"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "inside"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "Platform"), "{texts:?}");
    fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn the_library_inserts_views_and_the_outline_selects_them() {
    let src = "view App {\n    VStack {\n        Text(\"first\")\n    }\n}\n";
    let (project, file, mut s) = design_project("library", src);
    // The Outline lists the views of the file; a click selects one.
    assert!(s.texts().iter().any(|t| t == "Outline"), "{:?}", s.texts());
    click_label(&mut s, "VStack");
    assert!(
        s.texts().iter().filter(|t| *t == "VStack").count() >= 2,
        "{:?}",
        s.texts()
    );
    // The Library inserts a button inside the selected container, and a toggle with its own state after it.
    click_label(&mut s, "Library");
    click_label(&mut s, "Button");
    click_label(&mut s, "Toggle");
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert!(saved.contains("@State var isOn = false"), "{saved}");
    assert!(
        saved.contains("        Text(\"first\")\n        Button(\"Button\") {\n        }\n        Toggle(\"Toggle\", isOn: $isOn)\n    }"),
        "{saved}"
    );
    // A search narrows the Library.
    let search = s.rects_of("TextField")[0];
    click(&mut s, search);
    for c in "slid".chars() {
        s.handle(InputEvent::Char(c));
        s.frame();
    }
    assert!(s.texts().iter().any(|t| t == "Slider"));
    assert!(!s.texts().iter().any(|t| t == "Divider"));
    fs::remove_dir_all(project.root()).unwrap();
}
