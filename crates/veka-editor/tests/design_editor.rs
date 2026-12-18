use std::{cell::RefCell, fs, rc::Rc};
use veka::lang::Program;
use veka::ui::{InputEvent, PointerButton, prelude::*};
use veka_editor::{EDITOR_VIEW, EDITOR_VK};
use veka_project::{Layout, Project};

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
