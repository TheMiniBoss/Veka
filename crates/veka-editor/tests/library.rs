//! The Library tab: the packages of the open project, activating them, the restart banner.
//!
//! One test: the user library (`VEKA_LIBRARY`) is set for the whole process.

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use veka::lang::{Program, System, Val};
use veka::ui::prelude::*;
use veka::ui::{InputEvent, PointerButton};
use veka_editor::library::Library;
use veka_editor::{EDITOR_VIEW, EDITOR_VK};
use veka_project::{Layout, Project};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("veka-editor-library-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

struct Host {
    manifest: String,
    library: Rc<Library>,
    files: veka_system::FsSystem,
}

impl System for Host {
    fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
        match name {
            "launchFiles" => Some(Ok(Val::from(vec![Val::from(self.manifest.as_str())]))),
            "appVersion" => Some(Ok(Val::from("0.1.0"))),
            "updateStatus" => Some(Ok(Val::record([("state", Val::from("idle"))]))),
            _ => self
                .library
                .call(name, args)
                .or_else(|| self.files.call(name, args)),
        }
    }
}

fn click(s: &mut Surface, r: Rect) {
    let p = r.center();
    s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position: p,
        button: PointerButton::Primary,
    });
    // The tap, then what its `.onChange` sets.
    s.frame();
    s.frame();
}

/// The tab whose title is `title` (the first text of that title: the tab bar comes before the content).
fn tab(s: &Surface, title: &str) -> Rect {
    let texts = s.texts();
    let rects = s.rects_of("Text");
    assert_eq!(texts.len(), rects.len());
    let i = texts
        .iter()
        .position(|t| t == title)
        .unwrap_or_else(|| panic!("{title} in {texts:?}"));
    rects[i]
}

fn get(v: &Val, field: &str) -> Val {
    match v {
        Val::Record(f) => f
            .iter()
            .find(|(k, _)| &**k == field)
            .map(|(_, v)| v.clone())
            .unwrap(),
        _ => panic!("not a record: {v:?}"),
    }
}

#[test]
fn library_tab() {
    let d = tmp("tab");
    // SAFETY: the only test of this file, before any thread reads the environment.
    unsafe {
        std::env::set_var("VEKA_LIBRARY", d.join("UserLibrary"));
        std::env::set_var("VEKA_PLAYER", d.join("VekaPlayer"));
    }
    let project = Project::create(&d, "App", Layout::Folder).unwrap();
    write(
        &project.root().join("Addons/tmb/fireworks/addon.vk"),
        r#"{ id: "tmb/fireworks", name: "Fireworks", version: "1.2.0", entry: "Main.vk", permissions: ["files"] }"#,
    );
    write(
        &project.root().join("Addons/tmb/fireworks/Main.vk"),
        "view Fireworks {\n    Text(\"*\")\n}\n",
    );
    let plugin = d.join("hello");
    write(
        &plugin.join("plugin.vk"),
        r#"{ id: "veka/hello", name: "Hello", version: "1.0.0", abi: "1.0", author: "Veka" }"#,
    );
    let library = Rc::new(Library::new());
    let root = project.root().to_string_lossy().replace('\\', "/");

    // Installing a plugin in the user library: its info first (sha256 of its files).
    let info = library
        .call("packageInfo", &[Val::from(plugin.to_string_lossy().as_ref())])
        .unwrap()
        .unwrap();
    assert_eq!(get(&info, "kind"), Val::from("plugin"));
    assert_eq!(
        get(&info, "sha256"),
        Val::from(veka_project::library::package_sha256(&plugin).as_str())
    );
    let installed = library
        .call(
            "installPackage",
            &[
                Val::from(plugin.to_string_lossy().as_ref()),
                Val::from(root.as_str()),
                Val::Bool(false),
            ],
        )
        .unwrap()
        .unwrap();
    assert_eq!(get(&installed, "source"), Val::from("library"));

    let host = Rc::new(Host {
        manifest: project.manifest_path().to_string_lossy().into_owned(),
        library: library.clone(),
        files: veka_system::FsSystem::new(),
    });
    let p = Program::new(EDITOR_VK);
    p.set_system(host);
    let mut s = Surface::new(p.view(EDITOR_VIEW));
    s.resize(Size::new(1280.0, 780.0), 1.0);
    s.frame();
    s.frame();
    let library_tab = tab(&s, "Library");
    click(&mut s, library_tab);
    let texts = s.texts();
    assert_eq!(Program::take_runtime_error(), None);
    for t in ["Library", "Fireworks 1.2.0", "Hello 1.0.0", "Install…"] {
        assert!(texts.iter().any(|x| x == t), "{t} in {texts:?}");
    }
    let uninstall = tab(&s, "Uninstall…");
    click(&mut s, uninstall);
    assert!(s.texts().iter().any(|t| t.starts_with("Uninstall ")));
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
        assert_eq!(Program::take_runtime_error(), None);
        assert!(Path::new(&get(&installed, "dir").to_string()).is_dir());
        assert!(project.root().join("Addons/tmb/fireworks/addon.vk").is_file());
    }
    assert!(
        !texts.iter().any(|x| x.contains("Restart the editor")),
        "{texts:?}"
    );

    // Activating the plugin: a restart is needed (the editor loaded no plugin for this project).
    let also = library
        .call(
            "setPackageActive",
            &[
                Val::from(root.as_str()),
                Val::from("plugin"),
                Val::from("veka/hello"),
                Val::from("1.0.0"),
                Val::Bool(true),
            ],
        )
        .unwrap()
        .unwrap();
    assert_eq!(also, Val::from(Vec::<Val>::new()));
    let lib = library
        .call("libraryPackages", &[Val::from(root.as_str())])
        .unwrap()
        .unwrap();
    assert_eq!(get(&lib, "restartNeeded"), Val::Bool(true));
    // The tab reads the Library again when it is shown.
    let preview_tab = tab(&s, "Preview");
    click(&mut s, preview_tab);
    let library_tab = tab(&s, "Library");
    click(&mut s, library_tab);
    let texts = s.texts();
    assert!(
        texts.iter().any(|x| x.contains("Restart the editor")),
        "{texts:?}"
    );
    assert!(texts.iter().any(|x| x == "Deactivate"), "{texts:?}");
    assert_eq!(Program::take_runtime_error(), None);

    // Deactivating it: no restart needed any more.
    library
        .call(
            "setPackageActive",
            &[
                Val::from(root.as_str()),
                Val::from("plugin"),
                Val::from("veka/hello"),
                Val::from("1.0.0"),
                Val::Bool(false),
            ],
        )
        .unwrap()
        .unwrap();
    let lib = library
        .call("libraryPackages", &[Val::from(root.as_str())])
        .unwrap()
        .unwrap();
    assert_eq!(get(&lib, "restartNeeded"), Val::Bool(false));

    // Export: the plan, the sheet, and the app.
    let plan = library
        .call("exportPlan", &[Val::from(root.as_str())])
        .unwrap()
        .unwrap();
    assert_eq!(get(&plan, "name"), Val::from("App"));
    assert_eq!(get(&plan, "errors"), Val::from(Vec::<Val>::new()));
    let project_tab = tab(&s, "Project");
    click(&mut s, project_tab);
    let export_button = tab(&s, "Export App…");
    click(&mut s, export_button);
    let texts = s.texts();
    assert_eq!(Program::take_runtime_error(), None);
    assert!(
        texts.iter().any(|t| t.starts_with("Export App for ")),
        "{texts:?}"
    );
    assert!(texts.iter().any(|t| t == "Runtime plugins: none"), "{texts:?}");

    let dest = d.join("Exports");
    let export = |dest: &Path| {
        library
            .call(
                "exportApp",
                &[
                    Val::from(root.as_str()),
                    Val::from(dest.to_string_lossy().as_ref()),
                    Val::from(Vec::<Val>::new()),
                ],
            )
            .unwrap()
            .unwrap()
    };
    // No player: the reason, not a runtime error.
    let r = export(&dest);
    assert_eq!(get(&r, "app"), Val::from(""));
    assert!(
        matches!(get(&r, "error"), Val::Str(e) if e.contains("was not found")),
        "{r:?}"
    );
    write(&d.join("VekaPlayer"), "player");
    let r = export(&dest);
    assert_eq!(get(&r, "error"), Val::from(""));
    let Val::Str(app) = get(&r, "app") else {
        panic!("{r:?}")
    };
    assert!(Path::new(&*app).is_dir(), "{app}");
}
