//! The `veka/dock` plugin (`plugins/dock`), built and loaded like any plugin, in a `.vk` without a window:
//! panels in zones and tabs, a click on a tab, closing, dragging a tab onto each side or the center of a
//! zone, Escape during a drag, and the handles of the cuts. The layout is a text `@State`.
//!
//! One test: the user library (`VEKA_LIBRARY`) is set for the whole process.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use veka_app::{App, WindowDesc, plugins};
use veka_foundation::{Key, Modifiers};
use veka_project::{Dependency, Layout, Project, VersionReq};
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("veka-ffi-dock-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn lib_name(stem: &str) -> String {
    if cfg!(windows) {
        format!("{stem}.dll")
    } else if cfg!(target_os = "macos") {
        format!("lib{stem}.dylib")
    } else {
        format!("lib{stem}.so")
    }
}

/// Builds `veka-plugin-dock` in its own target folder and gives its library.
fn build_dock() -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    // target/<profile>/deps/plugin_views-… → target/
    let target = exe
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("plugin-test");
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let status = Command::new(cargo)
        .args(["build", "-q", "-p", "veka-plugin-dock", "--target-dir"])
        .arg(&target)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .status()
        .expect("cargo build");
    assert!(status.success(), "the dock plugin does not build");
    let lib = target.join("debug").join(lib_name("veka_plugin_dock"));
    assert!(lib.is_file(), "{} not found", lib.display());
    lib
}

/// A project that activates `id`, its `.vk` being `source`.
fn project(name: &str, id: &str, source: &str) -> Project {
    let dir = tmp(name);
    let mut p = Project::create(&dir, "App", Layout::Folder).unwrap();
    write(&p.resolve("Sources/App.vk"), source);
    p.manifest.plugins = vec![Dependency {
        id: id.into(),
        version: VersionReq::parse("^1.0").unwrap(),
    }];
    p.save().unwrap();
    p
}

fn surface(program: &veka_lang::Program, view: &str) -> Surface {
    let mut s = Surface::new(program.view(view));
    s.resize(Size::new(600.0, 400.0), 1.0);
    s.frame();
    s
}

const APP_VK: &str = r#"view App {
    @State var layout = "veka-dock 1\nsplit horizontal\n  0.3 tabs scene* inspector\n  0.7 tabs viewport*\n"
    VStack(spacing: 0) {
        dock.Space(layout: $layout) {
            dock.Panel(id: "scene", title: "Scene") { Text("scene body") }
            dock.Panel(id: "inspector", title: "Inspector") { Text("inspector body") }
            dock.Panel(id: "viewport", title: "Viewport", closable: false) { Text("viewport body") }
        }
        Text("[\(layout)]")
    }
}
view NotAPanel {
    @State var layout = ""
    dock.Space(layout: $layout) {
        Text("loose")
    }
}
"#;

/// The rectangle of the text `text`.
fn rect_of(s: &Surface, text: &str) -> Rect {
    s.rects_of("Text")
        .into_iter()
        .zip(s.texts())
        .find(|(_, t)| t == text)
        .map(|(r, _)| r)
        .unwrap_or_else(|| panic!("`{text}` not shown: {:?}", s.texts()))
}

/// The zone (drop destination) under `p`.
fn zone_of(s: &Surface, p: Point) -> Rect {
    s.rects_of("dropDestination")
        .into_iter()
        .find(|r| r.contains(p))
        .unwrap_or_else(|| panic!("no zone at {p:?}"))
}

fn send(s: &mut Surface, events: impl IntoIterator<Item = InputEvent>) {
    for e in events {
        s.handle(e);
        s.frame();
    }
}

fn click_at(s: &mut Surface, p: Point) {
    send(
        s,
        [
            InputEvent::PointerMoved { position: p },
            InputEvent::PointerDown {
                position: p,
                button: PointerButton::Primary,
            },
            InputEvent::PointerUp {
                position: p,
                button: PointerButton::Primary,
            },
        ],
    );
}

/// Drags the tab `title` to `to`, in steps; `escape` presses Escape before the release.
fn drag_tab(s: &mut Surface, title: &str, to: Point, escape: bool) {
    let from = rect_of(s, title).center();
    send(
        s,
        [
            InputEvent::PointerMoved { position: from },
            InputEvent::PointerDown {
                position: from,
                button: PointerButton::Primary,
            },
        ],
    );
    for k in 1..=8 {
        let t = k as f32 / 8.0;
        let p = Point::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        send(s, [InputEvent::PointerMoved { position: p }]);
    }
    if escape {
        send(
            s,
            [InputEvent::Key {
                key: Key::Escape,
                modifiers: Modifiers::default(),
                pressed: true,
                repeat: false,
            }],
        );
    }
    send(
        s,
        [InputEvent::PointerUp {
            position: to,
            button: PointerButton::Primary,
        }],
    );
}

/// The layout, as the `.vk` shows it.
fn layout(s: &Surface) -> String {
    let t = s.texts();
    let l = t
        .iter()
        .find(|t| t.starts_with('['))
        .expect("the layout is shown");
    l.trim_start_matches('[').trim_end_matches(']').to_string()
}

#[test]
fn dock_plugin() {
    let library = tmp("library");
    // SAFETY: the only test of this file, before any thread reads the environment.
    unsafe { std::env::set_var("VEKA_LIBRARY", &library) };
    veka::install_plugin_views();
    let lib = build_dock();

    let p = project("dock", "veka/dock", APP_VK);
    let dir = p.root().join("Plugins/veka/dock");
    write(
        &dir.join("plugin.vk"),
        &fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/dock/plugin.vk"))
            .unwrap(),
    );
    fs::create_dir_all(dir.join("bin")).unwrap();
    fs::copy(&lib, dir.join("bin").join(lib.file_name().unwrap())).unwrap();

    let program = App::new().window_vk_program(WindowDesc::new("App"), p.resolve("Sources/App.vk"), "App");
    assert!(program.errors().is_empty(), "{:?}", program.errors());
    assert_eq!(plugins::loaded().len(), 1);

    let mut s = surface(&program, "App");
    let texts = s.texts();
    // Two zones: the tabs (a × for the closable ones) and the shown panel.
    assert_eq!(
        texts[..7],
        [
            "Scene",
            "×",
            "Inspector",
            "×",
            "scene body",
            "Viewport",
            "viewport body"
        ],
        "{texts:?}"
    );
    let scene_x = rect_of(&s, "Scene").x();
    let viewport_x = rect_of(&s, "Viewport").x();
    assert!(
        (viewport_x - 600.0 * 0.3).abs() < 20.0,
        "the cut follows its share: {viewport_x}"
    );
    assert!(scene_x < 20.0);

    // A click on a tab shows its panel, and the layout keeps it.
    let tab = rect_of(&s, "Inspector").center();
    click_at(&mut s, tab);
    assert!(
        s.texts().contains(&"inspector body".to_string()),
        "{:?}",
        s.texts()
    );
    assert!(layout(&s).contains("tabs scene inspector*"), "{}", layout(&s));

    // Dragging a tab onto the right side of the other zone cuts it.
    let vp = rect_of(&s, "viewport body");
    let zone_right = Point::new(590.0, vp.center().y);
    drag_tab(&mut s, "Inspector", zone_right, false);
    assert_eq!(
        layout(&s),
        "veka-dock 1\nsplit horizontal\n  0.3 tabs scene*\n  0.35 tabs viewport*\n  0.35 tabs inspector*\n",
    );

    // Escape during a drag: nothing moves.
    let before = layout(&s);
    let scene_body = rect_of(&s, "scene body").center();
    drag_tab(&mut s, "Viewport", scene_body, true);
    assert_eq!(layout(&s), before);

    // Onto the center of a zone: in its tabs; the zone it left closes.
    drag_tab(&mut s, "Viewport", scene_body, false);
    assert_eq!(
        layout(&s),
        "veka-dock 1\nsplit horizontal\n  0.462 tabs scene viewport*\n  0.538 tabs inspector*\n",
    );

    // Onto the bottom of a zone: a cut in rows.
    let ib = zone_of(&s, rect_of(&s, "inspector body").center());
    drag_tab(
        &mut s,
        "Scene",
        Point::new(ib.center().x, ib.max_y() - 10.0),
        false,
    );
    let l = layout(&s);
    assert!(
        l.contains("split vertical\n    0.5 tabs inspector*\n    0.5 tabs scene*\n"),
        "{l}"
    );

    // Closing a panel: it leaves and stays out.
    let close = {
        let texts = s.texts();
        let rects = s.rects_of("Text");
        let i = texts.iter().position(|t| t == "Scene").unwrap();
        assert_eq!(texts[i + 1], "×");
        rects[i + 1]
    };
    click_at(&mut s, close.center());
    let l = layout(&s);
    assert!(l.ends_with("hidden scene\n"), "{l}");
    assert!(!s.texts().contains(&"Scene".to_string()));

    // A handle of a cut keeps its new share in the layout.
    let vp = rect_of(&s, "Viewport");
    let handle = {
        let ib = rect_of(&s, "Inspector");
        Point::new(ib.x() - 12.0, 200.0)
    };
    let _ = vp;
    send(
        &mut s,
        [
            InputEvent::PointerMoved { position: handle },
            InputEvent::PointerDown {
                position: handle,
                button: PointerButton::Primary,
            },
            InputEvent::PointerMoved {
                position: Point::new(handle.x - 100.0, 200.0),
            },
            InputEvent::PointerUp {
                position: Point::new(handle.x - 100.0, 200.0),
                button: PointerButton::Primary,
            },
        ],
    );
    let l2 = layout(&s);
    assert_ne!(l2, l, "the share changed");

    // A child that is not a panel: the error, where the space is.
    let bad = surface(&program, "NotAPanel").texts();
    assert!(
        bad.iter()
            .any(|t| t.contains("each child of a Space is a `Panel")),
        "{bad:?}"
    );
    plugins::shutdown();
}
