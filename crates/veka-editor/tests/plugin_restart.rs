//! A project opened after the start, whose file uses a plugin that is not loaded: the preview offers to
//! restart in place of an error.

use std::cell::Cell;
use std::fs;
use std::path::Path;
use std::rc::Rc;

use veka::lang::{Program, System, Val};
use veka::ui::prelude::*;
use veka::ui::{InputEvent, PointerButton};
use veka_editor::library::Library;
use veka_editor::{EDITOR_VIEW, EDITOR_VK};
use veka_project::packages::{PackageKind, set_active};
use veka_project::{Layout, Project, Version};

struct Host {
    manifest: String,
    restarted: Rc<Cell<bool>>,
    library: Library,
    files: veka_system::FsSystem,
}

impl System for Host {
    fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
        match name {
            "launchFiles" => Some(Ok(Val::from(Vec::<Val>::new()))),
            "openFileDialog" => Some(Ok(Val::from(self.manifest.as_str()))),
            "restartEditor" => {
                assert_eq!(args, [Val::from(self.manifest.as_str())]);
                self.restarted.set(true);
                Some(Ok(Val::Bool(true)))
            }
            "appVersion" => Some(Ok(Val::from("0.1.0"))),
            "updateStatus" => Some(Ok(Val::record([("state", Val::from("idle"))]))),
            _ => self
                .library
                .call(name, args)
                .or_else(|| self.files.call(name, args)),
        }
    }
}

fn click(s: &mut Surface, title: &str) {
    // The last one: the menus, closed, have the same titles and come first.
    let i = s.texts().iter().rposition(|t| t == title);
    let i = i.unwrap_or_else(|| panic!("{title} in {:?}", s.texts()));
    let position = s.rects_of("Text")[i].center();
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerDown { position, button });
    s.handle(InputEvent::PointerUp { position, button });
    for _ in 0..4 {
        s.frame();
    }
}

#[test]
fn the_preview_offers_to_restart_for_a_plugin() {
    let d = std::env::temp_dir().join(format!("veka-editor-restart-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    let mut project = Project::create(&d, "App", Layout::Folder).unwrap();
    let plugin = project.root().join("Plugins/veka/waiting-test/1.0.0");
    fs::create_dir_all(&plugin).unwrap();
    fs::write(
        plugin.join("plugin.vk"),
        r#"{ id: "veka/waiting-test", name: "Waiting", version: "1.0.0", abi: "1.0", prefix: "waiting", views: ["Scene"] }"#,
    )
    .unwrap();
    let id = "veka/waiting-test";
    set_active(&mut project, PackageKind::Plugin, id, Version::new(1, 0, 0), true).unwrap();
    fs::write(
        project.root().join("Sources/App.vk"),
        "use waiting\n\nview App {\n    Scene {}\n}\n",
    )
    .unwrap();

    let restarted = Rc::new(Cell::new(false));
    let path = |p: &Path| p.to_string_lossy().replace('\\', "/");
    let p = Program::new(EDITOR_VK);
    p.set_system(Rc::new(Host {
        manifest: path(project.manifest_path()),
        restarted: restarted.clone(),
        library: Library::new(),
        files: veka_system::FsSystem::new(),
    }));
    let mut s = Surface::new(p.view(EDITOR_VIEW));
    s.resize(Size::new(1280.0, 780.0), 1.0);
    s.frame();
    s.frame();
    click(&mut s, "Open…");
    assert_eq!(Program::take_runtime_error(), None);
    let texts = s.texts();
    for t in [
        "Restart to see the preview",
        "Waiting is not loaded yet. Plugins are loaded when the editor starts.",
        "Restart the editor to load the plugins of this project.",
    ] {
        assert!(texts.iter().any(|x| x == t), "{t} in {texts:?}");
    }
    assert!(!texts.iter().any(|t| t.contains("aucun plugin")), "{texts:?}");
    click(&mut s, "Restart");
    assert!(restarted.get());
    assert_eq!(Program::take_runtime_error(), None);
    let _ = fs::remove_dir_all(&d);
}
