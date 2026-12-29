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

/// Clicks the text `label` where it shows, or the button named `label` to screen readers (the toolbar's icons
/// have no text).
fn click_label(surface: &mut Surface, label: &str) {
    let texts = surface.texts();
    let text = texts
        .iter()
        .zip(surface.rects_of("Text"))
        .find(|(t, r)| *t == label && r.width() > 0.0 && r.x() >= 0.0 && r.y() >= 0.0)
        .map(|(_, r)| r);
    // What a screen reader finds, an icon alone included.
    let named = |choice: bool| {
        let nodes = surface.accessibility_update().nodes;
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
        .unwrap_or_else(|| panic!("{label} in {texts:?}"));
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
    press(&mut s, KeyEquivalent::Character('3'), Modifiers::COMMAND);
    let editor = s.rects_of("TextEditorFrame")[0];
    click(&mut s, editor);
    s.handle(InputEvent::Char('Z'));
    s.frame();
    assert!(s.texts().iter().any(|t| t == "Unsaved changes"));
    // The menu at the bottom of the navigator opens the form of a new file, under the search.
    click_label(&mut s, "More");
    let rows = menu_rows(&s);
    click(&mut s, rows[0]);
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
    // Delete… is in the menu of its row.
    let texts = s.texts();
    let row = texts.iter().position(|t| t == "Details.vk").unwrap();
    let position = s.rects_of("Text")[row].center();
    let button = PointerButton::Secondary;
    s.handle(InputEvent::PointerMoved { position });
    s.handle(InputEvent::PointerDown { position, button });
    s.handle(InputEvent::PointerUp { position, button });
    s.frame();
    s.frame();
    let rows = menu_rows(&s);
    assert_eq!(rows.len(), 2, "{rows:?}");
    click(&mut s, rows[1]);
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
    fs::write(project.root().join(".veka-editor"), "split\n").unwrap();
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
    // The findings and their fixes are under the button of the toolbar.
    click_label(&mut s, "Issues");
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
    design_project_with(tag, src, &[])
}

/// [`design_project`] with other `screens` beside its first one, each showing its name.
fn design_project_with(tag: &str, src: &str, screens: &[&str]) -> (Project, std::path::PathBuf, Surface) {
    design_project_in(EDITOR_VK, tag, src, screens)
}

/// [`design_project_with`] in another `editor` than Veka's own.
fn design_project_in(
    editor: &str,
    tag: &str,
    src: &str,
    screens: &[&str],
) -> (Project, std::path::PathBuf, Surface) {
    let name = format!("veka-design-mode-{tag}-{}", std::process::id());
    let project = Project::create(&std::env::temp_dir(), &name, Layout::Folder).unwrap();
    let file = project.resolve(&project.manifest.entree);
    fs::write(&file, src).unwrap();
    for screen in screens {
        let code = format!("view {screen} {{\n    Text(\"{screen}\")\n}}\n");
        fs::write(file.with_file_name(format!("{screen}.vk")), code).unwrap();
    }
    fs::write(project.root().join(".veka-editor"), "design\n").unwrap();
    let files = Rc::new(RefCell::new(vec![
        project.manifest_path().to_string_lossy().into_owned(),
    ]));
    let program = Program::new(editor);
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

/// Undo gives the selection back with the code: the view that was moved stays the selected one.
#[test]
fn undoing_a_move_keeps_the_view_selected() {
    let src = "view App {\n    VStack {\n        Text(\"first\")\n        Text(\"second\")\n    }\n}\n";
    let z = KeyEquivalent::Character('z');
    let command_shift = Modifiers::COMMAND | Modifiers::SHIFT;
    for (tag, keys) in [
        ("undo-move", vec![Modifiers::COMMAND]),
        ("redo-move", vec![Modifiers::COMMAND, command_shift]),
    ] {
        let (project, file, mut s) = design_project(tag, src);
        click_label(&mut s, "first");
        press(&mut s, KeyEquivalent::ArrowDown, Modifiers::COMMAND);
        for modifiers in keys {
            press(&mut s, z, modifiers);
        }
        press(&mut s, KeyEquivalent::Character('d'), Modifiers::COMMAND);
        press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
        let saved = fs::read_to_string(&file).unwrap();
        assert_eq!(saved.matches("Text(\"first\")").count(), 2, "{tag}: {saved}");
        fs::remove_dir_all(project.root()).unwrap();
    }
}

/// A view deleted then brought back is selected again, with its Inspector.
#[test]
fn undoing_a_deletion_selects_the_view_again() {
    let src = "view App {\n    VStack {\n        Text(\"first\")\n        Text(\"second\")\n    }\n}\n";
    let (project, file, mut s) = design_project("undo-delete", src);
    click_label(&mut s, "first");
    let open = |s: &Surface| s.texts().iter().any(|t| t == "More options");
    assert!(open(&s), "{:?}", s.texts());
    press(&mut s, KeyEquivalent::Backspace, Modifiers::NONE);
    s.frame();
    assert!(!open(&s));
    press(&mut s, KeyEquivalent::Character('z'), Modifiers::COMMAND);
    s.frame();
    assert!(open(&s), "{:?}", s.texts());
    press(&mut s, KeyEquivalent::Character('d'), Modifiers::COMMAND);
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert_eq!(saved.matches("Text(\"first\")").count(), 2, "{saved}");
    fs::remove_dir_all(project.root()).unwrap();
}

/// What the toolbar says after a deletion shows whole, and Run stays where it is.
#[test]
fn a_long_status_shows_whole_and_leaves_run_in_place() {
    veka_editor::load_strings();
    let src = "view App {\n    VStack {\n        Text(\"first\")\n        Text(\"second\")\n    }\n}\n";
    let (project, _, mut s) = design_project("status", src);
    veka::ui::UserDefaults::standard().set("editorLanguage", &"fr".to_string());
    s.frame();
    s.frame();
    let run = |s: &Surface| button(s, "Lancer");
    let before = run(&s);
    click_label(&mut s, "first");
    press(&mut s, KeyEquivalent::Backspace, Modifiers::NONE);
    for i in 1..20 {
        s.frame_at(veka::foundation::Instant::from_nanos(i * 100_000_000));
    }
    dump(&s, "status-french");
    let room = |s: &Surface, text: &str| {
        let i = s.texts().iter().position(|t| t == text).unwrap();
        s.rects_of("Text")[i]
    };
    let unsaved = room(&s, "Modifications non enregistrées");
    let said = room(&s, "Text supprimé. Annuler le fait revenir.");
    // In the 220 points it had, both were cut.
    assert!(unsaved.max_x() - said.x() > 300.0, "{said:?} {unsaved:?}");
    assert!(unsaved.max_x() < before.x(), "{unsaved:?} {before:?}");
    assert_eq!(run(&s), before);
    fs::remove_dir_all(project.root()).unwrap();
}

/// In a small window with the Inspector, an app that doesn't say its size is previewed whole.
#[test]
fn the_preview_fits_a_small_canvas() {
    let src = "view App {\n    Text(\"first\")\n}\n";
    let (project, _, mut s) = design_project("small-canvas", src);
    s.resize(Size::new(1040., 680.), 1.);
    s.frame();
    click_label(&mut s, "first");
    for i in 1..20 {
        s.frame_at(veka::foundation::Instant::from_nanos(i * 100_000_000));
    }
    dump(&s, "small-canvas");
    let window = s.rects_of("windowPreview")[0];
    let inspector = s
        .rects_of("Panel")
        .into_iter()
        .max_by(|a, b| a.max_x().total_cmp(&b.max_x()))
        .unwrap();
    assert!(inspector.width() > 200.0 && window.width() > 300.0, "{window:?}");
    assert!(window.max_x() <= inspector.x(), "{window:?} {inspector:?}");
    fs::remove_dir_all(project.root()).unwrap();
}

/// In the smallest window, the navigator, the canvas and the Inspector are whole side by side.
#[test]
fn the_smallest_window_holds_the_inspector() {
    veka_editor::load_strings();
    // On a Mac, with the room of the traffic lights, in French and with a warning: the widest toolbar.
    let mac = EDITOR_VK.replace("if model == \"macos\" {", "if true {");
    assert_ne!(mac, EDITOR_VK);
    let src = "view App {\n    VStack {\n        Text(\"first\")\n        Image(systemName: \"star\")\n    }\n    .padding(16)\n}\n";
    let (project, _, mut s) = design_project_in(&mac, "WWWWWWWW smallest", src, &[]);
    veka::ui::UserDefaults::standard().set("editorLanguage", &"fr".to_string());
    let mut clock = 0;
    for (width, code) in [(1280., false), (800., false), (760., false), (760., true)] {
        s.resize(Size::new(width, 500.), 1.);
        s.frame();
        if code {
            press(&mut s, KeyEquivalent::Character('2'), Modifiers::COMMAND);
        } else {
            click_label(&mut s, "first");
        }
        for _ in 0..20 {
            clock += 100_000_000;
            s.frame_at(veka::foundation::Instant::from_nanos(clock));
        }
        dump(&s, &format!("smallest-{width}-{code}"));
        // The toolbar is as wide as the window, and its warning is whole.
        let bar = s.rects_of("OverflowStack")[0];
        assert!(
            bar.x() >= 8.0 && bar.max_x() <= width - 8.0,
            "{width} {code}: {bar:?}"
        );
        let warning = if width < 860. { "1" } else { "1 avertissement" };
        assert!(s.texts().iter().any(|t| t == warning), "{width} {code}");
        let panels = s.rects_of("Panel");
        assert!(
            panels.iter().all(|p| p.x() >= 8.0 && p.max_x() <= width),
            "{width} {code}: {panels:?}"
        );
        // Nor does the name of the project go under Run.
        let menu = s.rects_of("Picker")[0];
        let run = button(&s, "Lancer");
        assert!(menu.max_x() + 4.0 <= run.x(), "{width} {code}: {menu:?} {run:?}");
        let window = s.rects_of("windowPreview")[0];
        assert!(window.max_x() <= width, "{width} {code}: {window:?}");
        // The canvas doesn't cover the edge of the navigator.
        let navigator = panels.iter().min_by(|a, b| a.x().total_cmp(&b.x())).unwrap();
        assert!(
            navigator.max_x() + 8.0 <= window.x(),
            "{width} {code}: {navigator:?} {window:?}"
        );
        if code {
            continue;
        }
        assert!(
            s.texts()
                .iter()
                .any(|t| t == "Plus d’options" || t == "Plus d'options")
        );
        let inspector = panels
            .iter()
            .max_by(|a, b| a.max_x().total_cmp(&b.max_x()))
            .unwrap();
        assert!(
            window.max_x() <= inspector.x(),
            "{width}: {window:?} {inspector:?}"
        );
    }
    fs::remove_dir_all(project.root()).unwrap();
}

/// The dialogs in French, whose words are longer: the buttons of the alert stay on one line, and the lines of the
/// export sheet start where its title does.
#[test]
fn the_dialogs_are_tidy_in_french() {
    veka_editor::load_strings();
    veka::ui::UserDefaults::standard().set("editorLanguage", &"fr".to_string());
    let src = "view App {\n    Text(\"first\")\n}\n";
    for open in ["showDelete", "showExport"] {
        let editor = EDITOR_VK.replace(
            &format!("@State var {open} = false"),
            &format!("@State var {open} = true"),
        );
        assert_ne!(editor, EDITOR_VK);
        let (project, _, mut s) = design_project_in(&editor, open, src, &[]);
        for i in 1..20 {
            s.frame_at(veka::foundation::Instant::from_nanos(i * 100_000_000));
        }
        dump(&s, open);
        let rects = s.rects_of("Text");
        let place = |start: &str| {
            s.texts()
                .iter()
                .zip(&rects)
                .filter(|(t, r)| t.starts_with(start) && !t.contains('?') && r.x() > 0.0 && r.y() > 200.0)
                .map(|(_, r)| *r)
                .next_back()
                .unwrap_or_else(|| panic!("{start}"))
        };
        if open == "showDelete" {
            let (cancel, delete) = (place("Annuler"), place("Supprimer"));
            assert_eq!(cancel.height(), delete.height());
            assert_eq!(cancel.y(), delete.y());
        } else {
            let note = place("Les plugins de l'éditeur").x();
            assert_eq!(place("Modules").x(), note);
            assert_eq!(place("Plugins d'exécution").x(), note);
        }
        fs::remove_dir_all(project.root()).unwrap();
    }
}

/// Pictures of the outline, the Library and the size picker, with a symbol for each component.
#[test]
fn each_component_has_its_symbol() {
    let src = "view App {\n    @State var on = false\n    @State var name = \"\"\n    @State var amount = 0.5\n    VStack(spacing: 8) {\n        Text(\"Hello\")\n        HStack {\n            Button(\"Count\") {\n            }\n            Image(systemName: \"star\")\n        }\n        Toggle(\"Wifi\", isOn: $on)\n        TextField(\"Name\", text: $name)\n        Slider(value: $amount, in: 0...1)\n        ProgressView()\n    }\n    .padding(20)\n}\n";
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let (project, _, mut s) = design_project("component-symbols", src);
        s.set_system_appearance(scheme, None);
        let mut clock = 0;
        let mut settle = |s: &mut Surface| {
            for _ in 0..20 {
                clock += 100_000_000;
                s.frame_at(veka::foundation::Instant::from_nanos(clock));
            }
        };
        settle(&mut s);
        click_label(&mut s, "Hello");
        settle(&mut s);
        dump(&s, &format!("symbols-{scheme:?}"));
        press(
            &mut s,
            KeyEquivalent::Character('l'),
            Modifiers::COMMAND | Modifiers::SHIFT,
        );
        settle(&mut s);
        assert_eq!(Program::take_runtime_error(), None);
        assert!(s.texts().iter().any(|t| t == "See all views and symbols"));
        dump(&s, &format!("symbols-library-{scheme:?}"));
        fs::remove_dir_all(project.root()).unwrap();
    }
}

/// The actions of a view appear beside it at once: they don't cross the canvas from elsewhere.
#[test]
fn the_actions_appear_beside_the_view() {
    let src = "view App {\n    VStack {\n        Text(\"first\")\n        Text(\"second\")\n    }\n}\n";
    let (project, _, mut s) = design_project("bar-place", src);
    click_label(&mut s, "first");
    s.frame();
    let i = s.texts().iter().position(|t| t == "first").unwrap();
    let view = s.rects_of("Text")[i];
    let bar = s
        .rects_of("Capsule")
        .into_iter()
        .find(|r| r.width() == 152.0)
        .unwrap();
    assert!(
        (bar.center().y - view.center().y).abs() < 60.0,
        "{bar:?} {view:?}"
    );
    fs::remove_dir_all(project.root()).unwrap();
}

/// Stop is where Run was, whatever the toolbar shows around it.
#[test]
fn stop_takes_the_place_of_run() {
    // A distance a token writes exactly is a finding of the Design Check: its count is in the toolbar.
    let src = "view App {\n    VStack {\n        Text(\"first\")\n    }\n    .padding(16)\n}\n";
    let (project, _, mut s) = design_project("run-place", src);
    let place = |s: &Surface, title: &str| {
        let i = s
            .texts()
            .iter()
            .position(|t| t == title)
            .unwrap_or_else(|| panic!("{title}: {:?}", s.texts()));
        s.rects_of("Text")[i].center()
    };
    assert!(s.texts().iter().any(|t| t == "1 warning"), "{:?}", s.texts());
    let run = place(&s, "Run");
    click_label(&mut s, "Run");
    s.frame();
    let stop = place(&s, "Stop");
    assert!((run.x - stop.x).abs() < 4.0, "{run:?} {stop:?}");
    fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn design_mode_edits_the_view_picked_on_the_canvas() {
    let src = "view App {\n    VStack {\n        Text(\"first\")\n        Text(\"second\")\n    }\n}\n";
    let (project, file, mut s) = design_project("edit", src);
    // Design: the canvas without the code.
    assert!(!code_shown(&s));
    // Nothing is selected: neither its properties nor its actions are there.
    assert!(!s.texts().iter().any(|t| t == "More options"));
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
    // Escape selects the parent of the selected view, then nothing.
    click_label(&mut s, "second");
    press(&mut s, KeyEquivalent::Escape, Modifiers::NONE);
    assert!(s.texts().iter().any(|t| t == "Spacing"), "{:?}", s.texts());
    press(&mut s, KeyEquivalent::Escape, Modifiers::NONE);
    assert!(!s.texts().iter().any(|t| t == "More options"), "{:?}", s.texts());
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
    // The Outline, the navigator of Design mode, lists the views of the file; a click selects one.
    assert!(s.texts().iter().any(|t| t == "VStack"), "{:?}", s.texts());
    click_label(&mut s, "VStack");
    assert!(
        s.texts().iter().filter(|t| *t == "VStack").count() >= 2,
        "{:?}",
        s.texts()
    );
    // The Library inserts a button inside the selected container, and a toggle with its own state after it.
    // The usual views first: one click adds the view, and the Library closes.
    click_label(&mut s, "Library");
    click_label(&mut s, "Button");
    assert!(!s.texts().iter().any(|t| t == "See all views and symbols"));
    click_label(&mut s, "Library");
    click_label(&mut s, "See all views and symbols");
    click_label(&mut s, "Toggle");
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert!(saved.contains("@State var isOn = false"), "{saved}");
    assert!(
        saved.contains("        Text(\"first\")\n        Button(\"Button\") {\n        }\n        Toggle(\"Toggle\", isOn: $isOn)\n    }"),
        "{saved}"
    );
    // A search narrows the Library (its field, past the navigator's filter).
    let search = s
        .rects_of("TextField")
        .into_iter()
        .find(|r| r.x() > 300.0 && r.width() > 300.0)
        .unwrap_or_else(|| panic!("{:?}", s.rects_of("TextField")));
    click(&mut s, search);
    for c in "slid".chars() {
        s.handle(InputEvent::Char(c));
        s.frame();
    }
    assert!(s.texts().iter().any(|t| t == "Slider"));
    assert!(!s.texts().iter().any(|t| t == "Divider"));
    fs::remove_dir_all(project.root()).unwrap();
}

fn click_last(surface: &mut Surface, label: &str) {
    let texts = surface.texts();
    let i = texts
        .iter()
        .rposition(|t| t == label)
        .unwrap_or_else(|| panic!("{label} in {texts:?}"));
    let rect = surface.rects_of("Text")[i];
    click(surface, rect);
}

fn type_text(s: &mut Surface, text: &str) {
    for c in text.chars() {
        s.handle(InputEvent::Char(c));
        s.frame();
    }
}

#[test]
fn the_inspector_edits_the_selected_view() {
    let src = "view App {\n    VStack {\n        Text(\"Hello\")\n            .padding(.small)\n    }\n}\n";
    let (project, file, mut s) = design_project("inspector", src);
    // Nothing selected: no Inspector.
    assert!(!s.texts().iter().any(|t| t == "More options"), "{:?}", s.texts());
    click_label(&mut s, "Hello");
    // What the view has and its look first; the rest is under More options.
    let texts = s.texts();
    for expected in ["Padding", "small", "Size", "Color", "More options"] {
        assert!(texts.iter().any(|t| t == expected), "{expected} in {texts:?}");
    }
    assert!(!texts.iter().any(|t| t == "Opacity"), "{texts:?}");
    // The text is written quoted as it is typed in its field.
    // The Inspector's field (on the trailing side; the hidden sheets have fields too).
    let field = *s
        .rects_of("TextField")
        .iter()
        .find(|r| r.origin.x > 1000.0 && r.size.width > 0.0)
        .unwrap_or_else(|| panic!("{:?}", s.rects_of("TextField")));
    click(&mut s, field);
    press(&mut s, KeyEquivalent::Character('a'), Modifiers::COMMAND);
    type_text(&mut s, "Say \"hi\"");
    s.frame();
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert!(saved.contains("Text(\"Say \\\"hi\\\"\")"), "{saved}");
    // A shortcut replaces the padding, Default takes it away.
    let rect = button(&s, "Shortcuts for Padding");
    click(&mut s, rect);
    // The open menu's rows: Default, xxs, xs, small, medium, large…
    let rows = menu_rows(&s);
    assert_eq!(rows.len(), 8, "{rows:?}");
    click(&mut s, rows[5]);
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert!(saved.contains(".padding(.large)"), "{saved}");
    let rect = button(&s, "Shortcuts for Padding");
    click(&mut s, rect);
    let rows = menu_rows(&s);
    click(&mut s, rows[0]);
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert!(!saved.contains(".padding"), "{saved}");
    // Accessibility, under More options (in a taller window): its value opens the label's field, written quoted.
    click_label(&mut s, "More options");
    s.resize(Size::new(1280., 2400.), 1.);
    s.frame();
    s.frame();
    let texts = s.texts();
    let label = texts.iter().position(|t| t == "Accessibility").unwrap();
    let add = label + texts[label..].iter().position(|t| t == "None").unwrap();
    let rect = s.rects_of("Text")[add];
    click(&mut s, rect);
    let field = *s
        .rects_of("TextField")
        .iter()
        .rfind(|r| r.origin.x > 1000.0 && r.size.width > 0.0)
        .unwrap();
    click(&mut s, field);
    type_text(&mut s, "Greeting");
    press(&mut s, KeyEquivalent::Enter, Modifiers::NONE);
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert!(saved.contains(".accessibilityLabel(\"Greeting\")"), "{saved}");
    fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn a_text_shows_a_value_without_code() {
    let src = "view App {\n    @State var count = 0\n    VStack {\n        Text(\"Hello\")\n    }\n}\n";
    let (project, file, mut s) = design_project("text-value", src);
    click_label(&mut s, "Hello");
    let field = *s
        .rects_of("TextField")
        .iter()
        .find(|r| r.origin.x > 1000.0 && r.size.width > 0.0)
        .unwrap_or_else(|| panic!("{:?}", s.rects_of("TextField")));
    click(&mut s, field);
    press(&mut s, KeyEquivalent::Character('a'), Modifiers::COMMAND);
    type_text(&mut s, "Clicks: ");
    // Insert value adds the value's name in braces; {other} isn't a value and stays as written.
    click_last(&mut s, "Insert value");
    let rows: Vec<Rect> = s
        .rects_of("MenuItem")
        .into_iter()
        .filter(|r| r.size.width > 0.0)
        .collect();
    assert_eq!(rows.len(), 1, "{rows:?}");
    click(&mut s, rows[0]);
    click(&mut s, field);
    press(&mut s, KeyEquivalent::End, Modifiers::NONE);
    type_text(&mut s, " {other}");
    s.frame();
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert!(saved.contains("Text(\"Clicks: \\(count) {other}\")"), "{saved}");
    fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn a_custom_color_and_any_modifier_from_the_inspector() {
    let src =
        "view App {\n    VStack {\n        Text(\"Hello\")\n            .foregroundStyle(.Tint)\n    }\n}\n";
    let (project, file, mut s) = design_project("color-modifier", src);
    s.resize(Size::new(1280., 2600.), 1.);
    s.frame();
    s.frame();
    click_label(&mut s, "Hello");
    // Any color… writes one of its own, with its swatch to change it.
    open_menu(&mut s, "Tint");
    let rows = menu_rows(&s);
    // Any color…, Gradient…, Foreground, Foreground.secondary, Tint, Success, Warning, Danger, Default
    assert_eq!(rows.len(), 9, "{rows:?}");
    click(&mut s, rows[0]);
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert!(
        saved.contains(".foregroundStyle(rgb(0.02, 0.38, 0.85))"),
        "{saved}"
    );
    // A gradient keeps that color, and turns with its angle.
    open_menu(&mut s, "Custom");
    let rows = menu_rows(&s);
    click(&mut s, rows[1]);
    type_in(&mut s, "Angle", "90");
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert!(
        saved.contains(
            ".foregroundStyle(LinearGradient(colors: [rgb(0.02, 0.38, 0.85), rgb(0.02, 0.5, 0.62)], from: [0, 0.5], to: [1, 0.5]))"
        ),
        "{saved}"
    );
    // Add modifier…: found by a part of its name, then its arguments.
    click_label(&mut s, "More options");
    click_last(&mut s, "Add modifier…");
    let field = *s
        .rects_of("TextField")
        .iter()
        .rfind(|r| r.origin.x > 1000.0 && r.size.width > 0.0)
        .unwrap();
    click(&mut s, field);
    type_text(&mut s, "linel");
    assert!(s.texts().iter().any(|t| t == ".lineLimit"), "{:?}", s.texts());
    click_last(&mut s, ".lineLimit");
    let field = *s
        .rects_of("TextField")
        .iter()
        .rfind(|r| r.origin.x > 1000.0 && r.size.width > 0.0)
        .unwrap();
    click(&mut s, field);
    type_text(&mut s, "2");
    press(&mut s, KeyEquivalent::Enter, Modifiers::NONE);
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert!(saved.contains("            .lineLimit(2)\n"), "{saved}");
    assert!(s.texts().iter().any(|t| t == ".lineLimit(2)"), "{:?}", s.texts());
    fs::remove_dir_all(project.root()).unwrap();
}

/// Every advice the Design Check gives has its French text, the ones that name a token included.
#[test]
fn design_check_findings_speak_french() {
    let rules = include_str!("../../veka-lang/src/design.rs");
    let mut advice: Vec<String> = rules
        .split('"')
        .filter(|t| t.ends_with('.') && t.contains(' ') && t.starts_with(char::is_uppercase))
        .filter(|t| !t.contains('{') && !t.contains('\n'))
        .map(str::to_string)
        .collect();
    assert!(advice.len() > 15, "{advice:?}");
    let tokens = |family: &str, keys: Vec<&str>| {
        let names = keys.into_iter().filter_map(|k| k.split_once('.'));
        let uses = names.map(|(_, token)| format!("Use .{token} for this {family}."));
        uses.chain([format!("Choose a {family} token for this distance.")])
            .collect::<Vec<_>>()
    };
    advice.extend(tokens("spacing", Spacing::ALL.iter().map(|t| t.key()).collect()));
    advice.extend(tokens("radius", Radius::ALL.iter().map(|t| t.key()).collect()));
    let catalog: serde_json::Value =
        serde_json::from_str(include_str!("../../../apps/editor/Localizable.vktrad")).unwrap();
    let missing: Vec<_> = advice
        .iter()
        .filter(|a| {
            catalog["strings"][a.as_str()]["localizations"]["fr"]["stringUnit"]["value"]
                .as_str()
                .is_none_or(str::is_empty)
        })
        .collect();
    assert!(missing.is_empty(), "{missing:#?}");
}

#[test]
fn design_check_findings_show_on_the_canvas_and_in_the_inspector() {
    let src = "view App {\n    VStack {\n        Text(\"Hello\")\n            .padding(12)\n        Text(\"Fine\")\n    }\n}\n";
    let (project, file, mut s) = design_project("findings", src);
    s.resize(Size::new(1280., 1400.), 1.);
    s.frame();
    s.frame();
    // The app that starts fades in over the one that was there.
    let mut clock = 20_000u64;
    let mut settle = |s: &mut Surface| {
        for _ in 0..60 {
            clock += 16;
            s.frame_at(veka::foundation::Instant::from_nanos(clock * 1_000_000));
        }
    };
    settle(&mut s);
    // The canvas marks the view with a dot in the warning color.
    let warning = s.environment().color(&Token::Warning.into());
    let dots = |s: &Surface| {
        s.draw_list()
            .commands
            .iter()
            .filter(|c| {
                matches!(c, veka::graphics::DrawCommand::FillShape { shape: Shape::Circle, paint: Paint::Solid(p), .. } if *p == warning)
            })
            .count()
    };
    assert_eq!(dots(&s), 1);
    // Nothing is drawn over the app while it runs.
    click_label(&mut s, "Run");
    settle(&mut s);
    assert_eq!(dots(&s), 0);
    click_label(&mut s, "Stop");
    settle(&mut s);
    assert_eq!(dots(&s), 1);
    // The other view has nothing to say; the flagged one lists its finding, and its fix applies.
    click_label(&mut s, "Fine");
    assert!(!s.texts().iter().any(|t| t == "VG-SPACING-01"), "{:?}", s.texts());
    click_label(&mut s, "Hello");
    let texts = s.texts();
    assert!(texts.iter().any(|t| t == "VG-SPACING-01"), "{texts:?}");
    click_last(&mut s, "Use .medium");
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert!(saved.contains(".padding(.medium)"), "{saved}");
    s.frame();
    assert_eq!(dots(&s), 0);
    fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn data_values_and_button_steps_are_written_as_code() {
    let src = "view App {\n    VStack {\n        Button(\"Count\") {\n        }\n    }\n}\n";
    let (project, file, mut s) = design_project("actions", src);
    s.resize(Size::new(1280., 1400.), 1.);
    s.frame();
    s.frame();
    // Data: a number named count, in the navigator.
    click_label(&mut s, "Add value…");
    let name = *s
        .rects_of("TextField")
        .iter()
        .filter(|r| r.origin.y > 150.0)
        .find(|r| r.origin.x < 300.0 && r.size.width > 0.0)
        .unwrap_or_else(|| panic!("{:?}", s.texts()));
    click(&mut s, name);
    type_text(&mut s, "count");
    // Number: the kind menu's second choice (in the navigator).
    let picker = *s
        .rects_of("Picker")
        .iter()
        .rfind(|r| r.origin.x < 200.0 && r.size.width > 0.0)
        .unwrap();
    let at = Point::new(picker.origin.x + picker.size.width - 20.0, picker.center().y);
    s.handle(InputEvent::PointerMoved { position: at });
    click(&mut s, Rect::new(at.x, at.y, 0.0, 0.0));
    let rows: Vec<Rect> = s
        .rects_of("MenuItem")
        .into_iter()
        .filter(|r| r.size.width > 0.0)
        .collect();
    assert_eq!(rows.len(), 4, "{rows:?}");
    click(&mut s, rows[1]);
    click_last(&mut s, "Add");
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert!(saved.contains("@State var count = 0"), "{saved}");
    // Behavior: the button adds 1 to count.
    click_label(&mut s, "Count");
    let texts = s.texts();
    let add = texts.iter().rposition(|t| t == "Add step").unwrap();
    let rect = s.rects_of("Text")[add];
    s.handle(InputEvent::PointerMoved {
        position: rect.center(),
    });
    click(&mut s, rect);
    let rows: Vec<Rect> = s
        .rects_of("MenuItem")
        .into_iter()
        .filter(|r| r.size.width > 0.0)
        .collect();
    click(&mut s, rows[1]);
    // Under the button's title.
    let amount = *s
        .rects_of("TextField")
        .iter()
        .filter(|r| r.origin.x > 1000.0 && r.size.width > 0.0)
        .nth(1)
        .unwrap_or_else(|| panic!("{:?}", s.texts()));
    click(&mut s, amount);
    type_text(&mut s, "1");
    click_last(&mut s, "Add");
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert!(
        saved.contains("        Button(\"Count\") {\n            count += 1\n        }"),
        "{saved}"
    );
    assert!(s.texts().iter().any(|t| t == "Add 1 to count"), "{:?}", s.texts());
    fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn new_screen_writes_each_template_as_a_screen_that_reads() {
    let src = "view App {\n    Text(\"Home\")\n}\n";
    let (project, _, mut s) = design_project("screens", src);
    let templates = [
        ("Blank", ".font(.title)"),
        ("Overview", ".font(size: 96)"),
        ("List", "List {"),
        ("Detail", "LabeledContent(\"Created\""),
        ("Form", "Section(header: \"Contact\")"),
        ("Settings", "Picker(\"Theme\""),
        ("Empty state", "ContentUnavailableView("),
        ("Sign in", "SecureField("),
    ];
    for (i, (template, marker)) in templates.iter().enumerate() {
        click_label(&mut s, "New screen…");
        // The template's row.
        click_last(&mut s, template);
        // The name: Screen0, Screen1…
        let field = *s
            .rects_of("TextField")
            .iter()
            .rfind(|r| r.size.width > 0.0 && r.origin.x > 300.0)
            .unwrap();
        click(&mut s, field);
        press(&mut s, KeyEquivalent::Character('a'), Modifiers::COMMAND);
        type_text(&mut s, &format!("Screen{i}"));
        click_last(&mut s, "Create");
        let path = project.root().join("Sources").join(format!("Screen{i}.vk"));
        let written = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{template}: {e} {:?}", s.texts()));
        assert!(written.starts_with(&format!("view Screen{i} {{")), "{written}");
        assert!(!written.contains("NAME"), "{written}");
        assert!(written.contains(marker), "{template}: {written}");
        // It opens, and reads: Design mode shows no error.
        let texts = s.texts();
        assert!(
            !texts.iter().any(|t| t.starts_with("The code has an error")),
            "{template}: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| *t == format!("Screen{i}.vk")),
            "{template}: {texts:?}"
        );
        assert!(veka::lang::parse(&written).1.is_empty(), "{template}: {written}");
    }
    fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn outline_rows_are_moved_by_dragging() {
    let src = "view App {\n    VStack {\n        Text(\"first\")\n        HStack {\n        }\n        Text(\"second\")\n    }\n}\n";
    let (project, file, mut s) = design_project("drag", src);
    let drag = |s: &mut Surface, from: Rect, to: Rect| {
        let (a, b) = (from.center(), to.center());
        for (kind, p) in [
            ("down", a),
            ("move", Point::new(a.x + 10.0, a.y)),
            ("move", b),
            ("up", b),
        ] {
            let button = PointerButton::Primary;
            s.handle(match kind {
                "down" => InputEvent::PointerDown { position: p, button },
                "up" => InputEvent::PointerUp { position: p, button },
                _ => InputEvent::PointerMoved { position: p },
            });
            s.frame();
        }
        s.frame();
        assert_eq!(Program::take_runtime_error(), None);
    };
    // The Outline's rows, in order: VStack, Text, HStack, Text.
    let rows: Vec<Rect> = s
        .rects_of("draggable")
        .into_iter()
        .filter(|r| r.size.width > 0.0 && r.origin.x < 300.0)
        .collect();
    assert_eq!(rows.len(), 4, "{rows:?}");
    // "second" onto the HStack: inside it.
    drag(&mut s, rows[3], rows[2]);
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert!(
        saved.contains("        HStack {\n            Text(\"second\")\n        }\n    }"),
        "{saved}"
    );
    // "first" onto "second", now inside the HStack: right after it.
    let rows: Vec<Rect> = s
        .rects_of("draggable")
        .into_iter()
        .filter(|r| r.size.width > 0.0 && r.origin.x < 300.0)
        .collect();
    drag(&mut s, rows[1], rows[3]);
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert!(
        saved.contains(
            "        HStack {\n            Text(\"second\")\n            Text(\"first\")\n        }"
        ),
        "{saved}"
    );
    fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn library_views_are_dropped_on_the_canvas() {
    let src = "view App {\n    VStack {\n        Text(\"first\")\n        Text(\"second\")\n    }\n}\n";
    let (project, file, mut s) = design_project("drop", src);
    click_label(&mut s, "Library");
    click_label(&mut s, "See all views and symbols");
    let texts = s.texts();
    let i = texts.iter().position(|t| t == "Label").unwrap();
    // From the row's name: a button, whose click inserts the view, but whose press starts the drag once the
    // pointer moves.
    let from = s.rects_of("Text")[i].center();
    let j = texts.iter().position(|t| t == "first").unwrap();
    let first = s.rects_of("Text")[j];
    // The lower half of "first": after it.
    let to = Point::new(first.center().x, first.origin.y + first.size.height * 0.8);
    for (kind, p) in [
        ("down", from),
        ("move", Point::new(from.x + 10.0, from.y)),
        // The Library hides as the drag leaves it: the canvas under it takes the drop.
        ("move", to),
        ("move", to),
        ("up", to),
    ] {
        let button = PointerButton::Primary;
        s.handle(match kind {
            "down" => InputEvent::PointerDown { position: p, button },
            "up" => InputEvent::PointerUp { position: p, button },
            _ => InputEvent::PointerMoved { position: p },
        });
        s.frame();
    }
    s.frame();
    assert_eq!(Program::take_runtime_error(), None);
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert!(
        saved.contains("        Text(\"first\")\n        Label(\"Label\", systemImage: \"star\")\n        Text(\"second\")"),
        "{saved}"
    );
    assert_eq!(saved.matches("Label(").count(), 1, "{saved}");
    fs::remove_dir_all(project.root()).unwrap();
}

/// The visible menu rows (a Menu or a Picker that just opened).
fn menu_rows(s: &Surface) -> Vec<Rect> {
    s.rects_of("MenuItem")
        .into_iter()
        .filter(|r| r.size.width > 0.0)
        .collect()
}

/// Opens the Menu whose title is the last `label` on screen.
fn open_menu(s: &mut Surface, label: &str) {
    let texts = s.texts();
    let i = texts
        .iter()
        .rposition(|t| t == label)
        .unwrap_or_else(|| panic!("{label} in {texts:?}"));
    let rect = s.rects_of("Text")[i];
    s.handle(InputEvent::PointerMoved {
        position: rect.center(),
    });
    click(s, rect);
}

#[test]
fn screens_open_from_a_screen_link_and_a_button_step() {
    let src = "view App {\n    VStack {\n        Button(\"Go\") {\n        }\n    }\n}\n";
    let name = format!("veka-design-mode-navigation-{}", std::process::id());
    let project = Project::create(&std::env::temp_dir(), &name, Layout::Folder).unwrap();
    let file = project.resolve(&project.manifest.entree);
    fs::write(&file, src).unwrap();
    let detail = file.with_file_name("Detail.vk");
    fs::write(&detail, "view Detail {\n    Text(\"The detail page\")\n}\n").unwrap();
    fs::write(project.root().join(".veka-editor"), "design\n").unwrap();
    let files = Rc::new(RefCell::new(vec![
        project.manifest_path().to_string_lossy().into_owned(),
    ]));
    let program = Program::new(EDITOR_VK);
    program.set_system(Rc::new(veka_system::FsSystem::new().with_launch_files(files)));
    let mut s = Surface::new(program.view(EDITOR_VIEW));
    s.resize(Size::new(1280., 1400.), 1.);
    s.frame();
    s.frame();
    assert_eq!(Program::take_runtime_error(), None);
    // A step of the button: Go to a screen, Detail (the only other screen, already picked).
    click_label(&mut s, "Go");
    open_menu(&mut s, "Add step");
    let rows = menu_rows(&s);
    assert_eq!(rows.len(), 8, "{rows:?}");
    click(&mut s, rows[3]);
    click_last(&mut s, "Add");
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert!(
        saved.starts_with("import \"Detail.vk\"\n\nview App {\n    @State var path: [String] = []\n"),
        "{saved}"
    );
    assert!(
        saved.contains("    NavigationStack(path: $path) {\n        VStack {\n            Button(\"Go\") {\n                path.append(\"Detail\")\n            }\n        }\n        .navigationDestination(for: String.self) { screen in\n            if screen == \"Detail\" {\n                Detail()\n            }\n        }\n    }\n"),
        "{saved}"
    );
    // The button is still selected, and shows its step.
    assert!(s.texts().iter().any(|t| t == "Go to Detail"), "{:?}", s.texts());
    // A Screen link from the Library, then the screen it opens from the Inspector.
    click_label(&mut s, "Library");
    click_label(&mut s, "Screen link");
    open_menu(&mut s, "Choose a screen");
    let rows = menu_rows(&s);
    assert_eq!(rows.len(), 1, "{rows:?}");
    click(&mut s, rows[0]);
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert!(
        saved.contains("            NavigationLink(\"Detail\", value: \"Detail\")\n"),
        "{saved}"
    );
    assert_eq!(saved.matches("if screen == \"Detail\"").count(), 1, "{saved}");
    // The app goes to the screen, with its back button.
    let folder = file.parent().unwrap().to_path_buf();
    let app = Program::with_loader(&saved, veka::ui::schema::Schema::builtin(), move |p| {
        fs::read_to_string(folder.join(p)).map_err(|e| e.to_string())
    });
    assert!(app.errors().is_empty(), "{:?}", app.errors());
    let mut run = Surface::new(app.view("App"));
    run.resize(Size::new(600., 400.), 1.);
    run.frame();
    run.frame();
    click_label(&mut run, "Go");
    for _ in 0..60 {
        run.frame();
    }
    assert!(
        run.texts().iter().any(|t| t == "The detail page"),
        "{:?}",
        run.texts()
    );
    fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn a_screen_opens_in_a_sheet_and_closes_from_its_button() {
    let src = "view App {\n    VStack {\n        Button(\"About\") {\n        }\n    }\n}\n";
    let name = format!("veka-design-mode-sheet-{}", std::process::id());
    let project = Project::create(&std::env::temp_dir(), &name, Layout::Folder).unwrap();
    let file = project.resolve(&project.manifest.entree);
    fs::write(&file, src).unwrap();
    let about = file.with_file_name("About.vk");
    fs::write(&about, "view About {\n    VStack {\n        Text(\"Made with Veka\")\n        Button(\"Done\") {\n        }\n    }\n}\n").unwrap();
    fs::write(project.root().join(".veka-editor"), "design\n").unwrap();
    let files = Rc::new(RefCell::new(vec![
        project.manifest_path().to_string_lossy().into_owned(),
    ]));
    let program = Program::new(EDITOR_VK);
    program.set_system(Rc::new(veka_system::FsSystem::new().with_launch_files(files)));
    let mut s = Surface::new(program.view(EDITOR_VIEW));
    s.resize(Size::new(1280., 1400.), 1.);
    s.frame();
    s.frame();
    assert_eq!(Program::take_runtime_error(), None);
    // Open a screen in a sheet: About (the only other screen, already picked).
    click_label(&mut s, "About");
    open_menu(&mut s, "Add step");
    let rows = menu_rows(&s);
    assert_eq!(rows.len(), 8, "{rows:?}");
    click(&mut s, rows[6]);
    click_last(&mut s, "Add");
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert!(
        saved.contains("        Button(\"About\") {\n            showAbout = true\n        }\n"),
        "{saved}"
    );
    assert!(saved.contains(".sheet(isPresented: $showAbout) {"), "{saved}");
    assert!(
        s.texts().iter().any(|t| t == "Open About in a sheet"),
        "{:?}",
        s.texts()
    );
    // The screen can now be closed by a step.
    let shown = fs::read_to_string(&about).unwrap();
    assert!(shown.contains("    @Event close\n"), "{shown}");
    let shown = shown.replace(
        "Button(\"Done\") {\n        }",
        "Button(\"Done\") {\n            emit close\n        }",
    );
    fs::write(&about, &shown).unwrap();
    // The app opens the sheet, and Done closes it.
    let folder = file.parent().unwrap().to_path_buf();
    let app = Program::with_loader(&saved, veka::ui::schema::Schema::builtin(), move |p| {
        fs::read_to_string(folder.join(p)).map_err(|e| e.to_string())
    });
    assert!(app.errors().is_empty(), "{:?}", app.errors());
    let mut run = Surface::new(app.view("App"));
    run.resize(Size::new(600., 400.), 1.);
    run.frame();
    // A closed sheet has no size.
    let shown = |run: &Surface| run.rects_of("Sheet")[0].width() > 0.0;
    assert!(!shown(&run));
    click_label(&mut run, "About");
    for _ in 0..60 {
        run.frame();
    }
    assert!(shown(&run), "{:?}", run.texts());
    click_label(&mut run, "Done");
    for _ in 0..60 {
        run.frame();
    }
    assert!(!shown(&run), "{:?}", run.texts());
    fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn close_the_sheet_is_a_step_of_the_screen() {
    let src = "view App {\n    Button(\"Done\") {\n    }\n}\n";
    let (project, file, mut s) = design_project("close-sheet", src);
    s.resize(Size::new(1280., 1400.), 1.);
    s.frame();
    s.frame();
    click_label(&mut s, "Done");
    open_menu(&mut s, "Add step");
    let rows = menu_rows(&s);
    click(&mut s, rows[7]);
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert_eq!(
        saved,
        "view App {\n    @Event close\n    Button(\"Done\") {\n        emit close\n    }\n}\n"
    );
    assert!(
        s.texts().iter().any(|t| t == "Close the sheet"),
        "{:?}",
        s.texts()
    );
    fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn a_page_goes_to_another_page_and_back_from_its_steps() {
    let src = "view App {\n    VStack {\n        NavigationLink(\"Detail\", value: \"Detail\")\n    }\n}\n";
    let name = format!("veka-design-mode-pages-{}", std::process::id());
    let project = Project::create(&std::env::temp_dir(), &name, Layout::Folder).unwrap();
    let file = project.resolve(&project.manifest.entree);
    fs::write(&file, src).unwrap();
    let detail = file.with_file_name("Detail.vk");
    fs::write(&detail, "view Detail {\n    VStack {\n        Text(\"The detail page\")\n        Button(\"More\") {\n        }\n        Button(\"Back\") {\n        }\n    }\n}\n").unwrap();
    let more = file.with_file_name("More.vk");
    fs::write(&more, "view More {\n    Text(\"The more page\")\n}\n").unwrap();
    fs::write(project.root().join(".veka-editor"), "design\n").unwrap();
    let files = Rc::new(RefCell::new(vec![
        project.manifest_path().to_string_lossy().into_owned(),
    ]));
    let program = Program::new(EDITOR_VK);
    program.set_system(Rc::new(veka_system::FsSystem::new().with_launch_files(files)));
    let mut s = Surface::new(program.view(EDITOR_VIEW));
    s.resize(Size::new(1280., 1400.), 1.);
    s.frame();
    s.frame();
    assert_eq!(Program::take_runtime_error(), None);
    // The Detail screen, from the navigator.
    click_label(&mut s, "Detail.vk");
    assert_eq!(Program::take_runtime_error(), None);
    // More: Go to a screen, More (the only screen besides this one and the first one).
    click_label(&mut s, "More");
    open_menu(&mut s, "Add step");
    let rows = menu_rows(&s);
    click(&mut s, rows[3]);
    click_last(&mut s, "Add");
    assert!(s.texts().iter().any(|t| t == "Go to More"), "{:?}", s.texts());
    // Back: Go back, at once.
    click_label(&mut s, "Back");
    open_menu(&mut s, "Add step");
    let rows = menu_rows(&s);
    click(&mut s, rows[4]);
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&detail).unwrap();
    assert!(
        saved.starts_with("view Detail {\n    @Event go(String)\n    @Event back\n"),
        "{saved}"
    );
    assert!(saved.contains("emit go(\"More\")"), "{saved}");
    assert!(saved.contains("emit back"), "{saved}");
    let main = fs::read_to_string(&file).unwrap();
    assert!(main.contains(".on(go) { page in"), "{main}");
    assert!(main.contains(".on(back) {"), "{main}");
    // The app: Detail, then More, then back to Detail.
    let folder = file.parent().unwrap().to_path_buf();
    let app = Program::with_loader(&main, veka::ui::schema::Schema::builtin(), move |p| {
        fs::read_to_string(folder.join(p)).map_err(|e| e.to_string())
    });
    assert!(app.errors().is_empty(), "{:?}", app.errors());
    let mut run = Surface::new(app.view("App"));
    run.resize(Size::new(600., 400.), 1.);
    // The pages slide in: the clock moves on by steps of a tenth of a second.
    let mut t = 0u64;
    let mut settle = |run: &mut Surface| {
        for _ in 0..20 {
            t += 100_000_000;
            run.frame_at(veka::foundation::Instant::from_nanos(t));
        }
    };
    settle(&mut run);
    // The view with this text that is in the window (pages that slid away are outside it).
    let tap = |run: &mut Surface, text: &str| {
        let texts = run.texts();
        let rects = run.rects_of("Text");
        let r = texts
            .iter()
            .enumerate()
            .filter(|(i, t)| {
                *t == text
                    && rects[*i].size.width > 0.0
                    && rects[*i].center().x > 0.0
                    && rects[*i].center().x < 600.0
            })
            .map(|(i, _)| rects[i])
            .next_back()
            .unwrap_or_else(|| panic!("{text} in {texts:?} {rects:?}"));
        click(run, r);
    };
    let shown = |run: &Surface, text: &str| {
        let texts = run.texts();
        let rects = run.rects_of("Text");
        texts.iter().enumerate().any(|(i, t)| {
            t == text && rects[i].size.width > 0.0 && rects[i].center().x > 0.0 && rects[i].center().x < 600.0
        })
    };
    tap(&mut run, "Detail");
    settle(&mut run);
    assert!(shown(&run, "The detail page"), "{:?}", run.texts());
    // Its Back button takes the page away; then the Detail page again, and More.
    tap(&mut run, "Back");
    settle(&mut run);
    assert!(!shown(&run, "The detail page"), "{:?}", run.texts());
    tap(&mut run, "Detail");
    settle(&mut run);
    tap(&mut run, "More");
    settle(&mut run);
    assert!(shown(&run, "The more page"), "{:?}", run.texts());
    assert!(!shown(&run, "The detail page"), "{:?}", run.texts());
    fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn the_interface_speaks_french_from_the_view_menu() {
    veka_editor::load_strings();
    let src = "view App {\n    VStack(spacing: 12) {\n        Button(\"Cancel\") {\n        }\n    }\n}\n";
    let (project, _, mut s) = design_project("language", src);
    // View > Language offers each language in its own words; Français is kept as the editor's setting.
    let texts = s.texts();
    let language = texts.iter().position(|t| t == "Language").unwrap();
    assert_eq!(
        texts[language + 2..language + 5],
        ["System", "English", "Français"]
    );
    veka::ui::UserDefaults::standard().set("editorLanguage", &"fr".to_string());
    s.frame();
    s.frame();
    let texts = s.texts();
    for expected in [
        "Lancer",
        "Bibliothèque",
        "Code et aperçu",
        "Données",
        "Aperçu en direct",
        "Outils",
    ] {
        assert!(texts.iter().any(|t| t == expected), "{expected} in {texts:?}");
    }
    // What the editor says about what it does is in French too.
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let texts = s.texts();
    assert!(texts.iter().any(|t| t == "Enregistré : App.vk"), "{texts:?}");
    press(&mut s, KeyEquivalent::Character('r'), Modifiers::COMMAND);
    press(&mut s, KeyEquivalent::Character('.'), Modifiers::COMMAND);
    // Stop closed the console with what it says.
    let console = Modifiers::COMMAND | Modifiers::SHIFT;
    press(&mut s, KeyEquivalent::Character('y'), console);
    let texts = s.texts();
    for expected in [" démarré", " arrêté"] {
        assert!(
            texts.iter().any(|t| t.ends_with(expected)),
            "{expected} in {texts:?}"
        );
    }
    // The findings of the Design Check too, after their place and their rule.
    click_label(&mut s, "Problèmes");
    let texts = s.texts();
    let advice = "VG-SPACING-01 Utiliser .medium pour cet espacement.";
    assert!(texts.iter().any(|t| t.ends_with(advice)), "{texts:?}");
    // A click beside the list closes it.
    click_label(&mut s, "Cancel");
    // The previewed app keeps its own texts, and so does the Inspector's copy of them.
    click_label(&mut s, "Cancel");
    let texts = s.texts();
    assert!(texts.iter().any(|t| t == "Cancel"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "Plus d’options"), "{texts:?}");
    fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn undo_still_works_after_hiding_the_inspector() {
    let src = "view App {\n    VStack {\n        Text(\"first\")\n    }\n}\n";
    let (project, file, mut s) = design_project("inspector-undo", src);
    click_label(&mut s, "first");
    press(&mut s, KeyEquivalent::Character('d'), Modifiers::COMMAND);
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    assert_ne!(fs::read_to_string(&file).unwrap(), src);
    // View > Hide Inspector, then Show Inspector.
    for shown in [false, true] {
        press(
            &mut s,
            KeyEquivalent::Character('i'),
            Modifiers::COMMAND | Modifiers::ALT,
        );
        assert_eq!(s.texts().iter().any(|t| t == "More options"), shown);
    }
    // Back on the canvas, where Undo is the document's.
    click_label(&mut s, "first");
    press(&mut s, KeyEquivalent::Character('z'), Modifiers::COMMAND);
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    assert_eq!(fs::read_to_string(&file).unwrap(), src);
    fs::remove_dir_all(project.root()).unwrap();
}

/// `FsSystem`, with the documentation the editor adds; it keeps the pages asked for.
struct WithDocs(
    veka_system::FsSystem,
    veka_docs::Documentation,
    Rc<RefCell<Vec<String>>>,
);

impl veka::lang::System for WithDocs {
    fn call(&self, name: &str, args: &[veka::lang::Val]) -> Option<Result<veka::lang::Val, String>> {
        if let ("showDocumentation", [veka::lang::Val::Str(id)]) = (name, args) {
            self.2.borrow_mut().push(id.to_string());
        }
        self.1.call(name, args).or_else(|| self.0.call(name, args))
    }
}

/// The editor, with its documentation, on a project whose app is `src`, in `mode` (`code` or `design`).
fn documented_editor(tag: &str, mode: &str, src: &str) -> (Project, Surface, Rc<RefCell<Vec<String>>>) {
    let name = format!("veka-quick-help-{tag}-{}", std::process::id());
    let project = Project::create(&std::env::temp_dir(), &name, Layout::Folder).unwrap();
    fs::write(project.resolve(&project.manifest.entree), src).unwrap();
    fs::write(project.root().join(".veka-editor"), format!("{mode}\n")).unwrap();
    let files = Rc::new(RefCell::new(vec![
        project.manifest_path().to_string_lossy().into_owned(),
    ]));
    let shown = Rc::new(RefCell::new(Vec::new()));
    let program = Program::new(EDITOR_VK);
    program.set_system(Rc::new(WithDocs(
        veka_system::FsSystem::new().with_launch_files(files),
        veka_docs::Documentation::new(),
        shown.clone(),
    )));
    let mut s = Surface::new(program.view(EDITOR_VIEW));
    s.resize(Size::new(1280., 780.), 1.);
    s.frame();
    s.frame();
    assert_eq!(Program::take_runtime_error(), None);
    (project, s, shown)
}

/// An Option-click (Alt on Windows) at `position`.
fn option_click(s: &mut Surface, position: Point) {
    s.handle(InputEvent::Modifiers(Modifiers::ALT));
    for event in [
        InputEvent::PointerDown {
            position,
            button: PointerButton::Primary,
        },
        InputEvent::PointerUp {
            position,
            button: PointerButton::Primary,
        },
    ] {
        s.handle(event);
    }
    s.handle(InputEvent::Modifiers(Modifiers::NONE));
    s.frame();
    s.frame();
    assert_eq!(Program::take_runtime_error(), None);
}

/// Where the button that screen readers call `label` is.
fn button(s: &Surface, label: &str) -> Rect {
    let bounds = s
        .accessibility_update()
        .nodes
        .iter()
        .find(|(_, n)| n.label() == Some(label))
        .and_then(|(_, n)| n.bounds())
        .unwrap_or_else(|| panic!("no {label} button in {:?}", s.texts()));
    Rect::new(
        bounds.x0 as f32,
        bounds.y0 as f32,
        (bounds.x1 - bounds.x0) as f32,
        (bounds.y1 - bounds.y0) as f32,
    )
}

/// "Open Documentation" asks for the page `id` and opens the Documentation window.
fn opens_the_documentation(s: &mut Surface, shown: &RefCell<Vec<String>>, id: &str) {
    veka::ui::window::take_window_requests();
    click_label(s, "Open Documentation");
    assert_eq!(*shown.borrow(), [id]);
    assert_eq!(
        veka::ui::window::take_window_requests(),
        [veka::ui::window::WindowRequest::Open("documentation".into())]
    );
}

/// Option-clicking a name in the code shows its Quick Help, as in Xcode; a click elsewhere in the code puts
/// it away.
#[test]
fn option_click_shows_quick_help() {
    let (project, mut s, shown_pages) = documented_editor("code", "code", "Rectangle\n");
    let editor = s.rects_of("TextEditorFrame")[0];
    let word = Point::new(editor.x() + 24.0, editor.y() + 16.0);
    option_click(&mut s, word);
    opens_the_documentation(&mut s, &shown_pages, "view/Rectangle");
    assert!(!s.texts().iter().any(|t| t == "Open Documentation"));
    option_click(&mut s, word);
    let texts = s.texts();
    assert!(texts.iter().any(|t| t == "Open Documentation"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "View"), "{texts:?}");
    let close = button(&s, "Close");
    click(&mut s, close);
    let shown = |s: &Surface| s.texts().iter().any(|t| t == "Open Documentation");
    assert!(!shown(&s));
    // Escape and typing put it away too.
    option_click(&mut s, word);
    assert!(shown(&s));
    press(&mut s, KeyEquivalent::Escape, Modifiers::NONE);
    assert!(!shown(&s), "Escape");
    click(&mut s, Rect::new(word.x, word.y, 0.0, 0.0));
    option_click(&mut s, word);
    assert!(shown(&s));
    s.handle(InputEvent::Char('x'));
    s.frame();
    s.frame();
    assert!(!shown(&s), "typing");
    let _ = fs::remove_dir_all(project.root());
}

/// The card stays inside the code's column, its close button whole, wherever the word is; its summary is
/// shown as text, without Markdown's marks.
#[test]
fn quick_help_stays_inside_the_editor() {
    let src = format!("{}AsyncImage\n", " ".repeat(110));
    let (project, mut s, _) = documented_editor("edge", "code", &src);
    let editor = s.rects_of("TextEditorFrame")[0];
    // Along the first line, to the last word a click can reach.
    let mut x = editor.max_x() - 20.0;
    while x > editor.x() {
        option_click(&mut s, Point::new(x, editor.y() + 16.0));
        if s.texts().iter().any(|t| t == "Open Documentation") {
            break;
        }
        x -= 8.0;
    }
    let close = button(&s, "Close");
    assert!(x > editor.x() + 400.0, "the word is at {x} in {editor:?}");
    assert!(
        close.max_x() <= editor.max_x() - 12.0,
        "{close:?} past the editor {editor:?}"
    );
    let texts = s.texts();
    let summary = texts
        .iter()
        .find(|t| t.contains("fetched from a web address"))
        .unwrap_or_else(|| panic!("{texts:?}"));
    assert!(!summary.contains('`'), "{summary}");
    click(&mut s, close);
    assert!(!s.texts().iter().any(|t| t == "Open Documentation"));
    let _ = fs::remove_dir_all(project.root());
}

#[test]
fn the_inspector_opens_the_documentation() {
    let src = "view App {\n    VStack {\n        Text(\"Hello\")\n    }\n}\n";
    let (project, mut s, shown_pages) = documented_editor("tab", "design", src);
    s.resize(Size::new(1280., 2600.), 1.);
    s.frame();
    s.frame();
    click_label(&mut s, "Hello");
    click_label(&mut s, "More options");
    opens_the_documentation(&mut s, &shown_pages, "view/Text");
    let _ = fs::remove_dir_all(project.root());
}

/// The texts that take room on screen.
fn seen(s: &Surface) -> Vec<String> {
    let rects = s.rects_of("Text");
    let texts = s.texts().into_iter().zip(rects);
    texts.filter(|(_, r)| r.width() > 0.0).map(|(t, _)| t).collect()
}

#[test]
fn the_canvas_shows_the_view_of_the_file_or_the_one_picked() {
    let (project, file, _) = design_project("views", "view App {\n    Text(\"start\")\n}\n");
    fs::write(
        file.with_file_name("Shape.vk"),
        "view Shape {\n    Text(\"the shape\")\n}\n\nview Last {\n    Text(\"the last\")\n}\n",
    )
    .unwrap();
    // Opened again: the screens are read when a project opens.
    let files = Rc::new(RefCell::new(vec![
        project.manifest_path().to_string_lossy().into_owned(),
    ]));
    let program = Program::new(EDITOR_VK);
    program.set_system(Rc::new(veka_system::FsSystem::new().with_launch_files(files)));
    let mut s = Surface::new(program.view(EDITOR_VIEW));
    s.resize(Size::new(1280., 780.), 1.);
    s.frame();
    s.frame();
    let shows = |s: &Surface, text: &str| seen(s).iter().any(|t| t == text);
    click_label(&mut s, "Shape.vk");
    // The view named after the file, not the last one written.
    assert!(shows(&s, "the shape"), "{:?}", seen(&s));
    assert!(!shows(&s, "the last"), "{:?}", seen(&s));
    // The menu above the canvas: its name, then its arrow.
    let texts = s.texts();
    let menu = texts.windows(2).position(|t| t == ["Shape", "⌄"]).unwrap();
    let rect = s.rects_of("Text")[menu];
    click(&mut s, rect);
    let rows = menu_rows(&s);
    assert_eq!(rows.len(), 2, "{rows:?}");
    click(&mut s, rows[1]);
    assert!(shows(&s, "the last"), "{:?}", seen(&s));
    fs::remove_dir_all(project.root()).unwrap();
}

#[test]
fn the_previewed_app_keeps_its_values_behind_the_code() {
    let src = "view App {\n    @State var n = 0\n    Button(\"count \\(n)\") { n += 1 }\n}\n";
    let (project, _, mut s) = design_project("code-and-back", src);
    click_label(&mut s, "Run");
    click_label(&mut s, "count 0");
    assert!(seen(&s).iter().any(|t| t == "count 1"), "{:?}", seen(&s));
    click_label(&mut s, "Code");
    assert!(code_shown(&s));
    click_label(&mut s, "Design");
    assert!(seen(&s).iter().any(|t| t == "count 1"), "{:?}", seen(&s));
    fs::remove_dir_all(project.root()).unwrap();
}

/// The files' functions, but the folder dialog, whose title is kept.
struct Dialogs(veka_system::FsSystem, Rc<RefCell<Vec<String>>>);

impl veka::lang::System for Dialogs {
    fn call(&self, name: &str, args: &[veka::lang::Val]) -> Option<Result<veka::lang::Val, String>> {
        if name != "chooseFolderDialog" {
            return self.0.call(name, args);
        }
        if let [veka::lang::Val::Str(title)] = args {
            self.1.borrow_mut().push(title.to_string());
        }
        Some(Ok("".into()))
    }
}

#[test]
fn the_folder_dialog_speaks_the_language_of_the_editor() {
    veka_editor::load_strings();
    veka::ui::UserDefaults::standard().set("editorLanguage", &"fr".to_string());
    let titles: Rc<RefCell<Vec<String>>> = Rc::default();
    let program = Program::new(EDITOR_VK);
    program.set_system(Rc::new(Dialogs(veka_system::FsSystem::new(), titles.clone())));
    let mut s = Surface::new(program.view(EDITOR_VIEW));
    s.resize(Size::new(1280., 780.), 1.);
    s.frame();
    s.frame();
    click_label(&mut s, "Nouveau projet…");
    press(&mut s, KeyEquivalent::Enter, Modifiers::NONE);
    assert_eq!(*titles.borrow(), ["Où créer « MyApp » ?"], "{:?}", s.texts());
}

/// One button, which stays in its place: Run, then Stop. While the app runs, what serves to edit it is away and
/// the console is there; Stop brings everything back as it was.
#[test]
fn run_becomes_stop_and_leaves_only_the_app() {
    let (project, _, mut s) = design_project("run-stop", "view App {\n    Text(\"hello\")\n}\n");
    s.set_reduce_motion(true);
    let shows = |s: &Surface, text: &str| seen(s).iter().any(|t| t == text);
    click_label(&mut s, "hello");
    assert!(
        shows(&s, "More options") && shows(&s, "New screen…"),
        "{:?}",
        seen(&s)
    );
    let run = button(&s, "Run");
    click(&mut s, run);
    s.frame();
    let stop = button(&s, "Stop");
    assert!((stop.center().y - run.center().y).abs() < 1.0, "{run:?} {stop:?}");
    assert!(
        !shows(&s, "More options") && !shows(&s, "New screen…"),
        "{:?}",
        seen(&s)
    );
    assert!(s.texts().iter().any(|t| t == "Console"), "{:?}", s.texts());
    click(&mut s, stop);
    s.frame();
    button(&s, "Run");
    assert!(
        shows(&s, "More options") && shows(&s, "New screen…"),
        "{:?}",
        seen(&s)
    );
    assert!(!s.texts().iter().any(|t| t == "Console"), "{:?}", s.texts());
    fs::remove_dir_all(project.root()).unwrap();
}

/// The actions of the selected view are beside it on the canvas, and always whole on it.
#[test]
fn the_actions_follow_the_selected_view() {
    let src = "view App {\n    VStack {\n        Text(\"first\")\n        Spacer()\n        Text(\"last\")\n    }\n}\n";
    let (project, file, mut s) = design_project("actions-beside", src);
    s.set_reduce_motion(true);
    let mut at = Vec::new();
    for view in ["first", "last"] {
        click_label(&mut s, view);
        s.frame();
        s.frame();
        let i = s.texts().iter().rposition(|t| t == view).unwrap();
        let (text, delete) = (s.rects_of("Text")[i], button(&s, "Delete"));
        assert!(
            (text.center().y - delete.center().y).abs() < 4.0 && delete.x() > text.max_x(),
            "{view}: {text:?} {delete:?}"
        );
        at.push(delete);
    }
    assert!(at[1].y() > at[0].y() + 50.0, "{at:?}");
    click(&mut s, at[1]);
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert!(!saved.contains("last") && saved.contains("first"), "{saved}");
    fs::remove_dir_all(project.root()).unwrap();
}

/// The Library names its views in the language of the app.
#[test]
fn the_library_is_translated() {
    let catalog: serde_json::Value =
        serde_json::from_str(include_str!("../../../apps/editor/Localizable.vktrad")).unwrap();
    let start = EDITOR_VK.find("let libraryAll = [").unwrap();
    let end = start + EDITOR_VK[start..].find("\n    ]").unwrap();
    let mut names = 0;
    for line in EDITOR_VK[start..end].lines().filter(|l| l.contains("group: ")) {
        for key in ["name: \"", "detail: \""] {
            let text = line.split_once(key).unwrap().1.split('"').next().unwrap();
            let french = &catalog["strings"][text]["localizations"]["fr"]["stringUnit"]["value"];
            assert!(french.is_string(), "{text}");
            names += 1;
        }
    }
    assert!(names > 30, "{names}");
}

/// With no room at its sides, a view keeps its actions away from the views next to it.
#[test]
fn the_actions_never_hide_the_next_view() {
    let src = "view App {\n    @State var on = false\n    VStack {\n        Text(\"first\")\n        Button(\"Go\") {\n        }\n        Toggle(\"wide\", isOn: $on)\n        Text(\"last\")\n    }\n}\n";
    let (project, _, mut s) = design_project("actions-wide", src);
    s.set_reduce_motion(true);
    click_label(&mut s, "wide");
    s.frame();
    s.frame();
    let bar = s
        .rects_of("Capsule")
        .into_iter()
        .find(|r| r.width() == 152.0)
        .unwrap();
    for view in ["first", "Go", "wide", "last"] {
        let i = s.texts().iter().rposition(|t| t == view).unwrap();
        let text = s.rects_of("Text")[i];
        assert!(
            bar.y() > text.max_y() || bar.max_y() < text.y(),
            "{view}: {text:?} {bar:?}"
        );
    }
    fs::remove_dir_all(project.root()).unwrap();
}

/// Fix all applies every fix at once, and its button goes away with the last finding.
#[test]
fn fix_all_applies_every_fix() {
    let src =
        "view App {\n    VStack(spacing: 12) {\n        Text(\"a\")\n            .padding(8)\n    }\n}\n";
    let (project, file, mut s) = design_project("fix-all", src);
    click_label(&mut s, "Issues");
    click_label(&mut s, "Fix all");
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    assert!(
        saved.contains("VStack(spacing: .medium)") && saved.contains(".padding(.small)"),
        "{saved}"
    );
    assert!(
        !s.texts().iter().any(|t| t == "Design Check") || !seen(&s).iter().any(|t| t.contains("warning"))
    );
    fs::remove_dir_all(project.root()).unwrap();
}

/// A screen reader never finds a group and its only button with the same name.
#[test]
fn no_control_is_read_twice() {
    let (project, _, mut s) = design_project("read-once", "view App {\n    Text(\"hello\")\n}\n");
    let run = button(&s, "Run");
    click(&mut s, run);
    let nodes = s.accessibility_update().nodes;
    for (_, group) in nodes.iter().filter(|(_, n)| n.label().is_some()) {
        for (_, inside) in nodes.iter().filter(|(id, _)| group.children().contains(id)) {
            assert_ne!(
                group.label(),
                inside.label(),
                "{:?} in {:?}",
                inside.role(),
                group.role()
            );
        }
    }
    fs::remove_dir_all(project.root()).unwrap();
}

/// Every panel of the editor is Veka's `Panel`, at the same distance from the edges of the window. With
/// `VEKA_DUMP_DIR` set, writes the window there as `editor-panels.png`.
#[test]
fn the_panels_share_one_surface() {
    let (project, _, mut s) = design_project("panels", "view App {\n    Text(\"hello\")\n}\n");
    click_label(&mut s, "hello");
    press(
        &mut s,
        KeyEquivalent::Character('y'),
        Modifiers::COMMAND | Modifiers::SHIFT,
    );
    let docked = s.rects_of("Panel");
    assert_eq!(docked.len(), 3, "navigator, debug area and inspector: {docked:?}");
    let window = s.size();
    let left = docked.iter().map(|r| r.x()).fold(f32::MAX, f32::min);
    let right = docked.iter().map(|r| r.max_x()).fold(0.0, f32::max);
    assert_eq!((left, right), (8.0, window.width - 8.0), "{docked:?}");
    let library = button(&s, "Library");
    click(&mut s, library);
    assert_eq!(s.rects_of("Panel").len(), 4);
    for i in 0..60 {
        s.frame_at(veka::foundation::Instant::from_nanos(
            (20_000 + i * 16) * 1_000_000,
        ));
    }
    dump(&s, "editor-panels");
    // Escape closes the one that floats over the code.
    press(&mut s, KeyEquivalent::Escape, Modifiers::NONE);
    for _ in 0..3 {
        s.frame();
    }
    assert_eq!(s.rects_of("Panel").len(), 3);
    fs::remove_dir_all(project.root()).unwrap();
}

/// With `VEKA_DUMP_DIR` set, writes the window there as `name.png`, to check it by eye.
fn dump(s: &Surface, name: &str) {
    let Some(dir) = std::env::var_os("VEKA_DUMP_DIR") else {
        return;
    };
    let gpu = veka_render_wgpu::Gpu::headless().unwrap();
    let (width, height) = (s.size().width as u32, s.size().height as u32);
    let frame = veka_render_wgpu::FrameInfo {
        width,
        height,
        scale: 1.,
    };
    let bytes = veka_render_wgpu::render_to_rgba(&gpu, s.draw_list(), frame);
    let file = fs::File::create(std::path::Path::new(&dir).join(format!("{name}.png"))).unwrap();
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().unwrap().write_image_data(&bytes).unwrap();
}

/// Side by side, the window previewed is wider than its column: what is cut off no longer takes the clicks of
/// the panel's handle beside it.
#[test]
fn the_inspector_is_resized_beside_a_preview_wider_than_its_column() {
    let src = "window Main(title: \"Wide\", width: 1400, height: 500) {\n    App()\n}\n\nview App {\n    Rectangle().fill(.Tint)\n}\n";
    let (project, _, mut s) = design_project("wide", src);
    // The rectangle fills the window: it is picked in the navigator.
    click_label(&mut s, "Rectangle");
    let inspector = |s: &Surface| {
        let panels = s.rects_of("Panel");
        panels
            .into_iter()
            .max_by(|a, b| a.max_x().total_cmp(&b.max_x()))
            .unwrap()
    };
    let before = inspector(&s);
    let cut = s
        .rects_of("Rectangle")
        .into_iter()
        .any(|r| r.max_x() > before.x());
    assert!(cut, "the preview goes on under the Inspector");
    let button = PointerButton::Primary;
    let grab = Point::new(before.x() - 8.0, before.center().y);
    let to = Point::new(grab.x - 40.0, grab.y);
    s.handle(InputEvent::PointerMoved { position: grab });
    s.handle(InputEvent::PointerDown {
        position: grab,
        button,
    });
    s.handle(InputEvent::PointerMoved { position: to });
    s.handle(InputEvent::PointerUp { position: to, button });
    s.frame();
    s.frame();
    let after = inspector(&s);
    assert!(
        (after.width() - before.width() - 40.0).abs() < 1.0,
        "{before:?} {after:?}"
    );
    fs::remove_dir_all(project.root()).unwrap();
}

/// The navigator closes into its button: the toolbar over it does not move.
#[test]
fn the_toolbar_stays_in_place_when_the_navigator_closes() {
    let (project, _, mut s) = design_project("navigator-closes", "view App {\n    Text(\"hello\")\n}\n");
    let mut clock = 20_000u64;
    let mut step = |s: &mut Surface| {
        clock += 16;
        s.frame_at(veka::foundation::Instant::from_nanos(clock * 1_000_000));
    };
    for _ in 0..90 {
        step(&mut s);
    }
    let bar = |s: &Surface| ["Navigator", "Run", "Library"].map(|label| button(s, label));
    let before = bar(&s);
    let position = before[0].center();
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerDown { position, button });
    s.handle(InputEvent::PointerUp { position, button });
    for i in 0..60 {
        step(&mut s);
        if i == 5 {
            dump(&s, "navigator-closes");
        }
        assert_eq!(bar(&s), before, "frame {i}");
    }
    assert!(!seen(&s).iter().any(|t| t == "New screen…"), "{:?}", seen(&s));
    fs::remove_dir_all(project.root()).unwrap();
}

/// The titles of the questions about a file are in French too: their names go in a translated sentence.
#[test]
fn the_questions_about_a_file_are_translated() {
    let catalog = veka_editor::EDITOR_STRINGS;
    for key in ["Save changes to “%@”?", "Delete “%@”?", "Uninstall %@?"] {
        assert!(catalog.contains(&format!("\"{key}\": {{")), "{key}");
    }
}

/// In French, whose names are longer, nothing in the Inspector goes past its sides, even at its smallest width:
/// a row too wide would shift all the others with it.
#[test]
fn the_inspector_keeps_its_margins_in_french() {
    veka_editor::load_strings();
    let src = "view App {\n    @State var count = 0\n    @State var title = \"\"\n    @State var on = false\n    @State var unreadMessages = 0\n    VStack(spacing: 12) {\n        Button(\"Count\") {\n            count += 1\n            count += 2\n        }\n        Button(\"Empty\") {\n        }\n        Text(\"Hello\")\n            .foregroundStyle(.Tint)\n            .padding(13)\n        Toggle(\"Wifi\", isOn: $on)\n    }\n}\n";
    let screens = ["Profile", "Settings", "Notifications"];
    let (project, _, mut s) = design_project_with("french-inspector", src, &screens);
    veka::ui::UserDefaults::standard().set("editorLanguage", &"fr".to_string());
    s.resize(Size::new(1280., 2000.), 1.);
    s.frame();
    s.frame();
    let inspector = |s: &Surface| {
        let panels = s.rects_of("Panel");
        panels
            .into_iter()
            .max_by(|a, b| a.max_x().total_cmp(&b.max_x()))
            .unwrap()
    };
    let check = |s: &Surface, what: &str| {
        let panel = inspector(s);
        let mut seen = 0;
        for (t, r) in s.texts().iter().zip(s.rects_of("Text")) {
            let inside = r.width() > 0.0 && r.center().x > panel.x() && r.center().x < panel.max_x();
            if inside && r.y() > panel.y() {
                seen += 1;
                assert!(
                    r.x() >= panel.x() + 8.0 && r.max_x() <= panel.max_x() - 8.0,
                    "{what}: {t} {r:?} in {panel:?}"
                );
            }
        }
        assert!(seen > 8, "{what}: {:?}", s.texts());
    };
    click_label(&mut s, "Count");
    let handle = Point::new(inspector(&s).x() - 8.0, 400.0);
    let to = Point::new(handle.x + 200.0, handle.y);
    let button = PointerButton::Primary;
    for narrow in [false, true] {
        if narrow {
            s.handle(InputEvent::PointerMoved { position: handle });
            s.handle(InputEvent::PointerDown {
                position: handle,
                button,
            });
            s.handle(InputEvent::PointerMoved { position: to });
            s.handle(InputEvent::PointerUp { position: to, button });
            s.frame();
            s.frame();
        }
        for view in ["Count", "Empty", "Hello", "Wifi"] {
            click_label(&mut s, view);
            check(&s, &format!("{view}, narrow: {narrow}"));
            if view == "Empty" {
                // The form of a new step: a value to set, a number, a screen, a screen in a sheet.
                for (row, choice) in [(0, "count"), (1, "count"), (3, "Profile"), (6, "Profile")] {
                    open_menu(&mut s, "Ajouter une étape");
                    let rows = menu_rows(&s);
                    click(&mut s, rows[row]);
                    assert!(s.texts().iter().any(|t| t == choice), "{row}: {:?}", s.texts());
                    check(&s, &format!("the form of step {row}, narrow: {narrow}"));
                    dump(&s, &format!("inspector-french-{row}-{narrow}"));
                    click_last(&mut s, "Annuler");
                }
            }
        }
    }
    fs::remove_dir_all(project.root()).unwrap();
}

/// The panel of a plugin adds a tab with a long name: the Inspector stays closed until a view is picked, and its
/// rows then keep their margins.
#[test]
fn a_plugin_panel_leaves_the_inspector_in_place() {
    veka_editor::load_strings();
    let found = "let panels = isSource && root != \"\" ? pluginPanels(code, root) : []";
    assert!(EDITOR_VK.contains(found));
    let editor = EDITOR_VK.replace(
        found,
        "let panels = isSource && root != \"\" ? [{ plugin: \"veka/lyoka\", id: \"veka/lyoka/properties\", title: \"Propriétés Lyoka\", place: \"right\", view: \"lyoka.Properties\" }] : []",
    );
    let src = "view App {\n    @State var on = false\n    VStack(spacing: 12) {\n        Text(\"Hello\")\n            .padding(13)\n        Toggle(\"Wifi\", isOn: $on)\n    }\n}\n";
    let (project, _, mut s) = design_project_in(&editor, "plugin-inspector", src, &[]);
    veka::ui::UserDefaults::standard().set("editorLanguage", &"fr".to_string());
    let open = |s: &Surface| {
        s.texts()
            .iter()
            .any(|t| t == "Propriétés Lyoka" || t == "Propriétés")
    };
    let mut clock = 0;
    for frame in 0..30 {
        clock += 100_000_000;
        s.frame_at(veka::foundation::Instant::from_nanos(clock));
        assert!(!open(&s), "frame {frame}: {:?}", s.texts());
    }
    for view in ["Hello", "Wifi"] {
        click_label(&mut s, view);
        for _ in 0..20 {
            clock += 100_000_000;
            s.frame_at(veka::foundation::Instant::from_nanos(clock));
        }
        dump(&s, &format!("inspector-plugin-{view}"));
        assert!(open(&s), "{:?}", s.texts());
        let panel = s
            .rects_of("Panel")
            .into_iter()
            .max_by(|a, b| a.max_x().total_cmp(&b.max_x()))
            .unwrap();
        assert!(panel.max_x() <= 1280.0, "{panel:?}");
        let mut seen = 0;
        for (t, r) in s.texts().iter().zip(s.rects_of("Text")) {
            if r.width() > 0.0 && r.center().x > panel.x() && r.y() > panel.y() {
                seen += 1;
                assert!(
                    r.x() >= panel.x() + 8.0 && r.max_x() <= panel.max_x() - 8.0,
                    "{view}: {t} {r:?} in {panel:?}"
                );
            }
        }
        assert!(seen > 8, "{view}: {:?}", s.texts());
    }
    fs::remove_dir_all(project.root()).unwrap();
}

/// A value with a very long name is wider than the Inspector: the start of each row still shows.
#[test]
fn a_very_long_name_leaves_the_start_of_the_inspector_in_place() {
    let name = "a".repeat(60);
    let src = format!(
        "view App {{\n    @State var {name} = 0\n    VStack {{\n        Button(\"Count\") {{\n        }}\n    }}\n}}\n"
    );
    let (project, _, mut s) = design_project("long-name", &src);
    s.resize(Size::new(1280., 1600.), 1.);
    s.frame();
    s.frame();
    click_label(&mut s, "Count");
    let behavior = |s: &Surface| {
        let texts = s.texts();
        let at = texts.iter().position(|t| t == "Behavior").unwrap();
        s.rects_of("Text")[at].x()
    };
    let before = behavior(&s);
    open_menu(&mut s, "Add step");
    let rows = menu_rows(&s);
    click(&mut s, rows[1]);
    let wide = s.rects_of("Picker").iter().any(|r| r.width() > 400.0);
    assert!(wide, "{:?}", s.rects_of("Picker"));
    assert_eq!(behavior(&s), before);
    fs::remove_dir_all(project.root()).unwrap();
}

/// Types `text` in the last field read as `label`, in place of what it has.
fn type_in(s: &mut Surface, label: &str, text: &str) {
    let field = s
        .accessibility_update()
        .nodes
        .iter()
        .filter(|(_, n)| n.label() == Some(label) && format!("{:?}", n.role()) == "TextInput")
        .filter_map(|(_, n)| n.bounds())
        .next_back()
        .unwrap_or_else(|| panic!("no field {label}"));
    let at = Point::new(
        ((field.x0 + field.x1) / 2.0) as f32,
        ((field.y0 + field.y1) / 2.0) as f32,
    );
    click(s, Rect::new(at.x, at.y, 0.0, 0.0));
    press(s, KeyEquivalent::Character('a'), Modifiers::COMMAND);
    type_text(s, text);
    s.frame();
}

/// Any value can be typed, not only the ones of Veka, and the Design Check doesn't hold it against people.
#[test]
fn any_size_is_written_in_the_inspector() {
    let src = "view App {\n    VStack {\n        Text(\"Hello\")\n            .font(.title)\n    }\n}\n";
    let (project, file, mut s) = design_project("free", src);
    s.resize(Size::new(1280., 2400.), 1.);
    s.frame();
    s.frame();
    click_label(&mut s, "Hello");
    click_label(&mut s, "More options");
    for (label, value) in [
        ("Size", "43"),
        ("Weight", "650"),
        ("Letter spacing", "-1.5"),
        ("Width", "211"),
        ("Height", "77"),
        ("Rotation", "-8"),
        ("Corner radius", "19"),
    ] {
        type_in(&mut s, label, value);
    }
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    let saved = fs::read_to_string(&file).unwrap();
    for expected in [
        ".font(size: 43)",
        ".fontWeight(650)",
        ".tracking(-1.5)",
        ".frame(width: 211, height: 77)",
        ".rotationEffect(-8)",
        ".cornerRadius(19)",
    ] {
        assert!(saved.contains(expected), "{expected} in {saved}");
    }
    assert!(
        !s.texts().iter().any(|t| t.contains("warning")),
        "{:?}",
        s.texts()
    );
    fs::remove_dir_all(project.root()).unwrap();
}

/// Code shows the app beside it, which follows what is typed; it can be hidden, and stays so.
#[test]
fn code_keeps_the_app_beside_it() {
    let src = "view App {\n    Text(\"Hello\")\n}\n";
    let (project, _, mut s) = design_project("beside", src);
    click_label(&mut s, "Code");
    assert!(code_shown(&s));
    let apps = |s: &Surface| s.texts().iter().filter(|t| *t == "Hello").count();
    assert_eq!(apps(&s), 1);
    let rect = button(&s, "Hide preview");
    click(&mut s, rect);
    s.frame();
    assert!(code_shown(&s));
    click_label(&mut s, "Design");
    assert!(!code_shown(&s));
    click_label(&mut s, "Code");
    // Still hidden: the button offers to show it.
    button(&s, "Show preview");
    fs::remove_dir_all(project.root()).unwrap();
}

/// The preview takes any size typed under it.
#[test]
fn the_preview_takes_any_size() {
    let src = "view App {\n    Text(\"Hello\")\n}\n";
    let (project, _, mut s) = design_project("any-size", src);
    let rect = button(&s, "Any size");
    click(&mut s, rect);
    s.frame();
    type_in(&mut s, "Width of the preview", "517");
    type_in(&mut s, "Height of the preview", "333");
    s.frame();
    // The preview has that size (as large as the canvas lets it), and Phone gives another one.
    let shape = |s: &Surface| {
        let i = s.texts().iter().position(|t| t == "Hello").unwrap();
        let app = s.rects_of("Text")[i];
        (app.center().x, app.center().y)
    };
    let own = shape(&s);
    let rect = button(&s, "Phone");
    click(&mut s, rect);
    s.frame();
    s.frame();
    assert_ne!(own, shape(&s));
    fs::remove_dir_all(project.root()).unwrap();
}
