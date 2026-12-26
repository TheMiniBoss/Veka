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

/// With `VEKA_DUMP_DIR` set, writes the window there as `name.png`, to check it by eye.
fn snapshot(s: &Surface, name: &str) {
    let Some(dir) = std::env::var_os("VEKA_DUMP_DIR") else {
        return;
    };
    let gpu = veka_render_wgpu::Gpu::headless().unwrap();
    let frame = veka_render_wgpu::FrameInfo {
        width: 1280,
        height: 780,
        scale: 1.0,
    };
    let bytes = veka_render_wgpu::render_to_rgba(&gpu, s.draw_list(), frame);
    let file = fs::File::create(Path::new(&dir).join(format!("{name}.png"))).unwrap();
    let mut encoder = png::Encoder::new(file, 1280, 780);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().unwrap().write_image_data(&bytes).unwrap();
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

/// Opens the menu of the navigator, and clicks its row number `row`.
fn more(s: &mut Surface, row: usize) {
    let nodes = s.accessibility_update().nodes;
    let more = nodes.iter().filter(|(_, n)| n.label() == Some("More"));
    let b = more
        .filter_map(|(_, n)| n.bounds())
        .next_back()
        .expect("the menu");
    let (w, h) = ((b.x1 - b.x0) as f32, (b.y1 - b.y0) as f32);
    let rect = Rect::new(b.x0 as f32, b.y0 as f32, w, h);
    s.handle(InputEvent::PointerMoved {
        position: rect.center(),
    });
    click(s, rect);
    let rows: Vec<Rect> = s
        .rects_of("MenuItem")
        .into_iter()
        .filter(|r| r.width() > 0.0)
        .collect();
    assert_eq!(rows.len(), 3, "{rows:?}");
    click(s, rows[row]);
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
    // The add-ons and plugins, in the menu of the navigator.
    more(&mut s, 2);
    let texts = s.texts();
    assert_eq!(Program::take_runtime_error(), None);
    for t in [
        "Add-ons and plugins",
        "Fireworks 1.2.0",
        "Hello 1.0.0",
        "Install…",
    ] {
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
    // The page reads the Library again when it is shown: back to the file (⌘2), then the page.
    for pressed in [true, false] {
        s.handle(InputEvent::Key {
            key: KeyEquivalent::Character('2'),
            modifiers: Modifiers::COMMAND,
            pressed,
            repeat: false,
        });
    }
    s.frame();
    s.frame();
    more(&mut s, 2);
    let texts = s.texts();
    assert!(
        texts.iter().any(|x| x.contains("Restart the editor")),
        "{texts:?}"
    );
    for i in 0..90u64 {
        s.frame_at(veka::foundation::Instant::from_nanos(
            10_000_000_000 + i * 16_000_000,
        ));
    }
    snapshot(&s, "editor-packages");
    // Its switch turns it off, and there is nothing to restart for.
    let toggles = s.rects_of("Toggle");
    assert!(toggles.len() >= 2, "{toggles:?}");
    click(&mut s, toggles[1]);
    let texts = s.texts();
    assert!(
        !texts.iter().any(|x| x.contains("Restart the editor")),
        "{texts:?}"
    );
    // The add-on asks for files: its switch waits for the answer.
    let toggles = s.rects_of("Toggle");
    click(&mut s, toggles[0]);
    let texts = s.texts();
    assert!(texts.iter().any(|x| x == "Activate Fireworks?"), "{texts:?}");
    let active = |id: &str| {
        let saved = Project::open(project.root()).unwrap();
        saved
            .manifest
            .addons
            .iter()
            .chain(&saved.manifest.plugins)
            .any(|d| d.id == id)
    };
    assert!(!active("tmb/fireworks") && !active("veka/hello"));
    let title = texts.iter().position(|x| x == "Activate Fireworks?").unwrap();
    let cancel = texts[title..].iter().position(|x| x == "Cancel").unwrap();
    let cancel = s.rects_of("Text")[title + cancel];
    click(&mut s, cancel);
    assert!(!active("tmb/fireworks"));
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

    // Uninstalling a plugin from its row: the page stays, the question comes, and its files go.
    let row = s
        .texts()
        .iter()
        .zip(s.rects_of("Text"))
        .filter(|(t, r)| *t == "Uninstall…" && r.x() > 0.0)
        .map(|(_, r)| r)
        .max_by(|a, b| a.y().total_cmp(&b.y()))
        .unwrap();
    click(&mut s, row);
    assert_eq!(Program::take_runtime_error(), None);
    let texts = s.texts();
    assert!(!texts.iter().any(|t| t.contains("sha256")), "{texts:?}");
    let title = texts.iter().position(|t| t == "Uninstall Hello?").unwrap();
    let confirm = texts[title..].iter().position(|t| t == "Uninstall").unwrap();
    let confirm = s.rects_of("Text")[title + confirm];
    click(&mut s, confirm);
    assert_eq!(Program::take_runtime_error(), None);
    assert!(!Path::new(&get(&installed, "dir").to_string()).exists());
    let texts = s.texts();
    assert!(!texts.iter().any(|t| t == "Hello 1.0.0"), "{texts:?}");

    // Export: the plan, the sheet, and the app.
    let plan = library
        .call("exportPlan", &[Val::from(root.as_str())])
        .unwrap()
        .unwrap();
    assert_eq!(get(&plan, "name"), Val::from("App"));
    assert_eq!(get(&plan, "errors"), Val::from(Vec::<Val>::new()));
    // The project's page, in the same menu.
    more(&mut s, 1);
    let texts = s.texts();
    let at = texts.iter().rposition(|t| t == "Export App…").unwrap();
    let export_button = s.rects_of("Text")[at];
    click(&mut s, export_button);
    let texts = s.texts();
    assert_eq!(Program::take_runtime_error(), None);
    let system = match std::env::consts::OS {
        "macos" => "macOS",
        "windows" => "Windows",
        _ => "Linux",
    };
    let title = format!("Export App for {system}");
    assert!(texts.contains(&title), "{texts:?}");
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
