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
view Floating {
    @State var layout = "veka-dock 1\ntabs a* b c\n"
    VStack(spacing: 0) {
        dock.Space(layout: $layout) {
            dock.Panel(id: "a", title: "Alpha") { Text("alpha body") }
            dock.Panel(id: "b", title: "Beta") { Text("beta body") }
            dock.Panel(id: "c", title: "Gamma") { Text("gamma body") }
        }
        .frame(height: 300)
        Text("[\(layout)]")
    }
}
view Order {
    @State var layout = "veka-dock 1\nsplit horizontal\n  0.5 tabs a* b c\n  0.5 tabs d*\n"
    VStack(spacing: 0) {
        dock.Space(layout: $layout) {
            dock.Panel(id: "a", title: "Alpha") { Text("alpha body") }
            dock.Panel(id: "b", title: "Beta") { Text("beta body") }
            dock.Panel(id: "c", title: "Gamma") { Text("gamma body") }
            dock.Panel(id: "d", title: "Delta") { Text("delta body") }
        }
        .frame(height: 300)
        Text("[\(layout)]")
    }
}
view Groups {
    @State var layout = "veka-dock 1\ntabs a* d\noverlay b 20 40 260 180\noverlay c 320 40 260 180\n"
    VStack(spacing: 0) {
        dock.Space(layout: $layout) {
            dock.Panel(id: "a", title: "Alpha") { Text("alpha body") }
            dock.Panel(id: "b", title: "Beta") { Text("beta body") }
            dock.Panel(id: "c", title: "Gamma") { Text("gamma body") }
            dock.Panel(id: "d", title: "Delta") { Text("delta body") }
        }
        .frame(height: 300)
        Text("[\(layout)]")
        Spacer()
    }
}
view Far {
    @State var layout = "veka-dock 1\ntabs a*\noverlay b* 1700 240 320 240\n"
    VStack(spacing: 0) {
        dock.Space(layout: $layout) {
            dock.Panel(id: "a", title: "Alpha") { Text("alpha body") }
            dock.Panel(id: "b", title: "Beta") { Text("beta body") }
        }
        Text("[\(layout)]")
    }
}
view OneWindow {
    @State var layout = "veka-dock 1\ntabs a* b\nfloat c 100 120 260 160\n"
    @State var focus = ""
    VStack(spacing: 0) {
        dock.Space(layout: $layout, focused: $focus, allowNativeWindows: false) {
            dock.Panel(id: "a", title: "Alpha") { Text("alpha body") }
            dock.Panel(id: "b", title: "Beta") { Text("beta body") }
            dock.Panel(id: "c", title: "Gamma") { Text("gamma body") }
        }
        .frame(height: 300)
        Text("[\(layout)]")
        Text("focus \(focus)")
        Spacer()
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
    drag_points(s, from, to, escape);
}

/// Drags from `from` to `to`, in steps.
fn drag_from(s: &mut Surface, from: Point, to: Point) {
    drag_points(s, from, to, false);
}

fn drag_points(s: &mut Surface, from: Point, to: Point, escape: bool) {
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

    // A double click on a tab: the panel goes in its own window.
    let tab = rect_of(&s, "Viewport").center();
    click_at(&mut s, tab);
    click_at(&mut s, tab);
    let l = layout(&s);
    assert!(l.contains("\nfloat viewport "), "{l}");
    assert!(!s.texts().contains(&"viewport body".to_string()));
    let windows = s.floating_windows();
    assert_eq!(windows.len(), 1);
    assert_eq!((&*windows[0].id, &*windows[0].title), ("viewport", "Viewport"));
    // Its window shows a bar with its title, then the panel.
    let mut w = Surface::new(windows[0].content.clone());
    w.resize(windows[0].frame.size, 1.0);
    w.frame();
    assert_eq!(w.texts(), ["Viewport", "viewport body"]);
    // Moved by the person: the layout keeps the frame.
    (windows[0].on_move.clone().unwrap())(Rect::new(200.0, 150.0, 320.0, 240.0));
    s.frame();
    assert!(
        layout(&s).contains("\nfloat viewport 200 150 320 240\n"),
        "{}",
        layout(&s)
    );
    // A double click on its bar docks it back.
    let bar = rect_of(&w, "Viewport").center();
    click_at(&mut w, bar);
    click_at(&mut w, bar);
    s.frame();
    assert!(!layout(&s).contains("float"), "{}", layout(&s));
    assert!(s.floating_windows().is_empty());
    assert!(s.texts().contains(&"viewport body".to_string()));
    // Closing the window of a panel that cannot be closed docks it back too.
    let tab = rect_of(&s, "Viewport").center();
    click_at(&mut s, tab);
    click_at(&mut s, tab);
    let windows = s.floating_windows();
    windows[0].on_close.clone().unwrap().call();
    s.frame();
    assert!(
        !layout(&s).contains("float") && !layout(&s).contains("hidden viewport"),
        "{}",
        layout(&s)
    );

    // Panels floating inside the space: a tab dropped away from the sides and the middle of a zone.
    let mut f = surface(&program, "Floating");
    drag_tab(&mut f, "Beta", Point::new(150.0, 90.0), false);
    let l = layout(&f);
    assert!(l.contains("\noverlay b "), "{l}");
    assert!(f.texts().contains(&"beta body".to_string()), "{:?}", f.texts());
    let frame = |l: &str, id: &str| -> Vec<f32> {
        l.lines()
            .find_map(|x| x.strip_prefix(&format!("overlay {id} ")))
            .unwrap_or_else(|| panic!("{id} not inside: {l}"))
            .split(' ')
            .map(|n| n.parse().unwrap())
            .collect()
    };
    let before = frame(&l, "b");
    // Its bar moves it.
    let to = rect_of(&f, "Beta").center() + Vector::new(60.0, -20.0);
    // (Away from the sides and the middle of the zone under it.)
    drag_tab(&mut f, "Beta", to, false);
    let after = frame(&layout(&f), "b");
    assert_eq!(
        (after[0] - before[0], after[1] - before[1]),
        (60.0, -20.0),
        "{}",
        layout(&f)
    );
    // Its corner resizes it.
    // (The window button and the corner of the panel are drawn, with a tooltip.)
    let grip = f.rects_of("help")[1].center();
    drag_from(&mut f, grip, grip + Vector::new(30.0, 20.0));
    let sized = frame(&layout(&f), "b");
    assert_eq!(
        (sized[2] - after[2], sized[3] - after[3]),
        (30.0, 20.0),
        "{}",
        layout(&f)
    );
    // Its bar dropped on the right side of a zone: docked there.
    drag_tab(&mut f, "Beta", Point::new(592.0, 150.0), false);
    let l = layout(&f);
    assert!(!l.contains("overlay"), "{l}");
    assert!(l.contains("split horizontal") && l.contains("tabs b*"), "{l}");
    // A double click on its bar docks it back in the first zone.
    let gamma_from = rect_of(&f, "Gamma").center();
    drag_tab(&mut f, "Gamma", Point::new(gamma_from.x + 40.0, 230.0), false);
    assert!(layout(&f).contains("\noverlay c "), "{}", layout(&f));
    let bar = rect_of(&f, "Gamma").center();
    click_at(&mut f, bar);
    click_at(&mut f, bar);
    assert!(!layout(&f).contains("overlay"), "{}", layout(&f));
    assert!(layout(&f).contains("tabs a c*"), "{}", layout(&f));
    // Its window button puts it in its own window, where it is.
    let gamma_from = rect_of(&f, "Gamma").center();
    drag_tab(&mut f, "Gamma", Point::new(gamma_from.x + 40.0, 230.0), false);
    let inside = frame(&layout(&f), "c");
    let pop = f.rects_of("help")[0].center();
    click_at(&mut f, pop);
    let l = layout(&f);
    assert!(!l.contains("overlay"), "{l}");
    assert!(
        l.contains(&format!("\nfloat c {} {} ", inside[0], inside[1])),
        "{l}"
    );
    assert_eq!(f.floating_windows().len(), 1);

    // Tabs in another order: dragged along their bar, or onto the bar of another zone.
    let mut o = surface(&program, "Order");
    let after_gamma = {
        let g = rect_of(&o, "Gamma");
        Point::new(g.max_x() + 8.0, g.center().y)
    };
    drag_tab(&mut o, "Alpha", after_gamma, false);
    assert!(layout(&o).contains("tabs b c a*\n"), "{}", layout(&o));
    let before_beta = {
        let b = rect_of(&o, "Beta");
        Point::new(b.x() + 4.0, b.center().y)
    };
    drag_tab(&mut o, "Delta", before_beta, false);
    assert_eq!(layout(&o), "veka-dock 1\ntabs d* b c a\n");

    // Groups floating inside the space: a group dropped on another joins its tabs.
    let mut g = surface(&program, "Groups");
    let beta_body = rect_of(&g, "beta body").center();
    drag_tab(&mut g, "Gamma", beta_body, false);
    assert!(
        layout(&g).contains("\noverlay b c* 20 40 260 180\n"),
        "{}",
        layout(&g)
    );
    assert!(g.texts().contains(&"gamma body".to_string()), "{:?}", g.texts());
    // Its tabs: a click shows one, a tab dragged away floats alone again.
    let beta = rect_of(&g, "Beta").center();
    click_at(&mut g, beta);
    assert!(
        layout(&g).contains("\noverlay b* c 20 40 260 180\n"),
        "{}",
        layout(&g)
    );
    drag_tab(&mut g, "Gamma", Point::new(450.0, 240.0), false);
    let l = layout(&g);
    assert!(
        l.contains("\noverlay b 20 40 260 180\n") && l.contains("\noverlay c "),
        "{l}"
    );
    // Back in the group, before Beta: then the whole group docks onto a tab bar.
    let before_beta = {
        let b = rect_of(&g, "Beta");
        Point::new(b.x() + 2.0, b.center().y)
    };
    drag_tab(&mut g, "Gamma", before_beta, false);
    assert!(
        layout(&g).contains("\noverlay c* b 20 40 260 180\n"),
        "{}",
        layout(&g)
    );
    // Its first tab out and back before the other: the group, now named after Beta, still takes it where
    // the pointer is (its bar did not move, the rectangles told for Gamma's group must not be used).
    drag_tab(&mut g, "Gamma", Point::new(450.0, 240.0), false);
    let before_beta = {
        let b = rect_of(&g, "Beta");
        Point::new(b.x() + 2.0, b.center().y)
    };
    drag_tab(&mut g, "Gamma", before_beta, false);
    assert!(
        layout(&g).contains("\noverlay c* b 20 40 260 180\n"),
        "{}",
        layout(&g)
    );
    let bar_end = {
        let b = rect_of(&g, "Beta");
        Point::new(b.max_x() + 40.0, b.center().y)
    };
    let after_delta = {
        let d = rect_of(&g, "Delta");
        Point::new(d.max_x() + 8.0, d.center().y)
    };
    drag_from(&mut g, bar_end, after_delta);
    assert_eq!(layout(&g), "veka-dock 1\ntabs a d c* b\n");

    // A group joined at its first tab takes the name of the new one, at the same place: its bar is still
    // found, a tab dropped before its first one goes first.
    let mut h = surface(&program, "Groups");
    let beta_bar = {
        let b = rect_of(&h, "Beta");
        Point::new(b.max_x() + 60.0, b.center().y)
    };
    let before_gamma = {
        let c = rect_of(&h, "Gamma");
        Point::new(c.x() + 2.0, c.center().y)
    };
    drag_from(&mut h, beta_bar, before_gamma);
    assert!(
        layout(&h).contains("\noverlay b* c 320 40 260 180\n"),
        "{}",
        layout(&h)
    );
    let before_beta = {
        let b = rect_of(&h, "Beta");
        Point::new(b.x() + 2.0, b.center().y)
    };
    drag_tab(&mut h, "Delta", before_beta, false);
    assert!(
        layout(&h).contains("\noverlay d* b c 320 40 260 180\n"),
        "{}",
        layout(&h)
    );

    // A group placed in a larger window (opened smaller): it shows inside the space, its place is kept.
    let mut far = surface(&program, "Far");
    far.frame();
    let beta = rect_of(&far, "Beta");
    assert!(beta.max_x() <= 600.0 && beta.max_y() <= 400.0, "{beta:?}");
    assert!(
        layout(&far).contains("\noverlay b* 1700 240 320 240\n"),
        "{}",
        layout(&far)
    );

    // The editor example in `.vk` (`examples/dock_editor.vk`): it reads and saves its layout in the
    // current folder, a temporary one here.
    let work = tmp("editor");
    std::env::set_current_dir(&work).unwrap();
    let editor = App::new().window_vk_program(
        WindowDesc::new("Editor"),
        Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/dock_editor.vk"),
        "Editor",
    );
    assert!(editor.errors().is_empty(), "{:?}", editor.errors());
    let mut e = surface(&editor, "Editor");
    for t in ["Scene", "Viewport", "Console", "Inspector", "Reset layout"] {
        assert!(e.texts().contains(&t.to_string()), "{t}: {:?}", e.texts());
    }
    let close = {
        let texts = e.texts();
        let i = texts.iter().position(|t| t == "Console").unwrap();
        e.rects_of("Text")[i + 1]
    };
    click_at(&mut e, close.center());
    assert!(e.texts().contains(&"Show console".to_string()), "{:?}", e.texts());
    let saved = fs::read_to_string(work.join("dock_editor_layout.txt")).unwrap();
    assert!(saved.contains("hidden console"), "{saved}");
    let show = rect_of(&e, "Show console").center();
    click_at(&mut e, show);
    assert!(
        !e.texts().contains(&"Show console".to_string()),
        "{:?}",
        e.texts()
    );
    assert!(e.texts().contains(&"Ready.".to_string()), "{:?}", e.texts());

    // From Rust: the same views and functions, a `State` as the layout.
    let rust_layout = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
    let seen = rust_layout.clone();
    let mut r = Surface::new(component(move || {
        let l = State::new(String::new());
        *seen.borrow_mut() = l.get();
        let panels = vec![
            veka::plugin_view(
                "dock.Panel",
                vec![("id", veka::Val::from("a")), ("title", veka::Val::from("Alpha"))],
                vec![Text("alpha body")],
            )
            .unwrap(),
            veka::plugin_view(
                "dock.Panel",
                vec![("id", veka::Val::from("b")), ("title", veka::Val::from("Beta"))],
                vec![Text("beta body")],
            )
            .unwrap(),
        ];
        veka::plugin_view("dock.Space", vec![("layout", veka::plugin_state(&l))], panels).unwrap()
    }));
    r.resize(Size::new(600.0, 400.0), 1.0);
    r.frame();
    assert!(r.texts().contains(&"alpha body".to_string()), "{:?}", r.texts());
    let beta = rect_of(&r, "Beta").center();
    click_at(&mut r, beta);
    let l = rust_layout.borrow().clone();
    assert!(l.contains("tabs a b*"), "{l}");
    let hidden = veka::plugin_call(
        "dock.hidden",
        vec![veka::Val::from("veka-dock 1\ntabs a*\nhidden b c\n")],
    )
    .unwrap();
    assert_eq!(
        hidden,
        veka::Val::from(vec![veka::Val::from("b"), veka::Val::from("c")])
    );
    assert!(veka::plugin_view("dock.Nope", vec![], vec![]).is_err());

    // One window (a host without other windows): a panel in its own window floats inside the space, a
    // double click on a tab too; the window button is gone. A click in a panel tells `focused:`.
    let mut one = surface(&program, "OneWindow");
    assert!(one.floating_windows().is_empty());
    assert!(
        one.texts().contains(&"gamma body".to_string()),
        "{:?}",
        one.texts()
    );
    let gamma = rect_of(&one, "gamma body").center();
    click_at(&mut one, gamma);
    assert!(one.texts().contains(&"focus c".to_string()), "{:?}", one.texts());
    let beta = rect_of(&one, "Beta").center();
    click_at(&mut one, beta);
    assert!(one.texts().contains(&"focus b".to_string()), "{:?}", one.texts());
    click_at(&mut one, beta);
    click_at(&mut one, beta);
    let l = layout(&one);
    assert!(
        !l.contains("\nfloat ") && l.contains("\noverlay b ") && l.contains("\noverlay c "),
        "{l}"
    );
    assert!(one.floating_windows().is_empty());
    assert!(
        one.texts().contains(&"beta body".to_string()),
        "{:?}",
        one.texts()
    );
    let alpha = rect_of(&one, "Alpha").center();
    click_at(&mut one, alpha);
    assert!(one.texts().contains(&"focus a".to_string()), "{:?}", one.texts());

    // `dock.activate`: a closed panel shown, a tab chosen, a group put over the others; from C too.
    let activate = |layout: &str, id: &str| {
        veka::plugin_call(
            "dock.activate",
            vec![veka::Val::from(layout), veka::Val::from(id)],
        )
        .unwrap()
    };
    assert_eq!(
        activate("veka-dock 1\ntabs hierarchy* curve\n", "curve"),
        veka::Val::from("veka-dock 1\ntabs hierarchy curve*\n")
    );
    assert_eq!(
        activate("veka-dock 1\ntabs a*\nhidden b\n", "b"),
        veka::Val::from("veka-dock 1\ntabs a b*\n")
    );
    assert_eq!(
        activate(
            "veka-dock 1\ntabs a*\noverlay b* c 10 10 200 100\noverlay d 50 50 200 100\n",
            "c"
        ),
        veka::Val::from("veka-dock 1\ntabs a*\noverlay d 50 50 200 100\noverlay b c* 10 10 200 100\n")
    );
    let from_c = unsafe {
        let args = [
            veka::veka_string(c"veka-dock 1\ntabs hierarchy* curve\n".as_ptr()),
            veka::veka_string(c"curve".as_ptr()),
        ];
        let t = veka::veka_plugin_call_text(c"dock.activate".as_ptr(), args.as_ptr(), args.len());
        assert!(!t.is_null());
        std::ffi::CStr::from_ptr(t).to_str().unwrap().to_string()
    };
    assert_eq!(from_c, "veka-dock 1\ntabs hierarchy curve*\n");
    let unknown = unsafe { veka::veka_plugin_call_text(c"dock.nope".as_ptr(), std::ptr::null(), 0) };
    assert!(unknown.is_null());

    // A child that is not a panel: the error, where the space is.
    let bad = surface(&program, "NotAPanel").texts();
    assert!(
        bad.iter()
            .any(|t| t.contains("each child of a Space is a `Panel")),
        "{bad:?}"
    );
    plugins::shutdown();
}
