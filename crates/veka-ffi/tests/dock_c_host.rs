//! The `veka/dock` plugin in a C host: loaded with `veka_plugin_load`, its `dock.Space` and `dock.Panel`
//! built with `veka_plugin_view`, the layout in a C text state (`veka_state_value`).
//!
//! One test: the user library (`VEKA_LIBRARY`) is set for the whole process.

use std::ffi::{CStr, CString};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use veka::*;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("veka-ffi-dock-c-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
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

/// Builds `veka-plugin-dock` and gives its package folder (`plugin.vk` and `bin/`) in `dir`.
fn dock_package(dir: &Path) -> PathBuf {
    let exe = std::env::current_exe().unwrap();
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
    let package = dir.join("veka").join("dock");
    fs::create_dir_all(package.join("bin")).unwrap();
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/dock/plugin.vk"),
        package.join("plugin.vk"),
    )
    .unwrap();
    fs::copy(&lib, package.join("bin").join(lib.file_name().unwrap())).unwrap();
    package
}

fn c(s: &str) -> CString {
    CString::new(s).unwrap()
}

fn last_error() -> String {
    let e = veka_last_error();
    if e.is_null() {
        String::new()
    } else {
        // SAFETY: a string of Veka.
        unsafe { CStr::from_ptr(e) }.to_string_lossy().into_owned()
    }
}

fn surface(e: Element) -> Surface {
    let mut s = Surface::new(e);
    s.resize(Size::new(600.0, 400.0), 1.0);
    s.frame();
    s
}

fn rect_of(s: &Surface, text: &str) -> Rect {
    s.rects_of("Text")
        .into_iter()
        .zip(s.texts())
        .find(|(_, t)| t == text)
        .map(|(r, _)| r)
        .unwrap_or_else(|| panic!("`{text}` not shown: {:?}", s.texts()))
}

fn pointer(s: &mut Surface, kind: &str, p: Point) {
    let button = PointerButton::Primary;
    s.handle(match kind {
        "down" => InputEvent::PointerDown { position: p, button },
        "up" => InputEvent::PointerUp { position: p, button },
        _ => InputEvent::PointerMoved { position: p },
    });
    s.frame();
}

thread_local! {
    static LAYOUT: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

/// `dock.Panel(id:, title:) { Text(body) }` from C.
fn panel(id: &CStr, title: &CStr, body: &CStr) -> *mut VekaElement {
    let params = [
        VekaParam {
            name: c"id".as_ptr(),
            value: veka_string(id.as_ptr()),
        },
        VekaParam {
            name: c"title".as_ptr(),
            value: veka_string(title.as_ptr()),
        },
    ];
    // SAFETY: parameters and one child of Veka.
    unsafe {
        let child = veka_text(body.as_ptr());
        veka_plugin_view(c"dock.Panel".as_ptr(), params.as_ptr(), 2, &child, 1)
    }
}

#[test]
fn dock_in_a_c_host() {
    let library = tmp("library");
    // SAFETY: the only test of this file, before any thread reads the environment.
    unsafe { std::env::set_var("VEKA_LIBRARY", &library) };
    let plugins = tmp("plugins");
    let package = dock_package(&plugins);
    // SAFETY: a C string.
    assert_eq!(
        unsafe { veka_plugin_load(c(package.to_str().unwrap()).as_ptr()) },
        0,
        "{}",
        last_error()
    );

    let e = component(|| {
        // SAFETY: a C string.
        let layout = unsafe { veka_state_new_string(std::ptr::null_mut(), c"".as_ptr()) };
        let text = veka_state_get_string(std::ptr::null_mut(), layout);
        // SAFETY: a string of Veka.
        LAYOUT.with(|l| *l.borrow_mut() = unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned());
        let panels = [
            panel(c"a", c"Alpha", c"alpha body"),
            panel(c"b", c"Beta", c"beta body"),
        ];
        let params = [VekaParam {
            name: c"layout".as_ptr(),
            value: veka_state_value(layout, VekaStateKind::String),
        }];
        // SAFETY: parameters and children of Veka.
        let space =
            unsafe { veka_plugin_view(c"dock.Space".as_ptr(), params.as_ptr(), 1, panels.as_ptr(), 2) };
        assert!(!space.is_null(), "{}", last_error());
        unsafe { element_from_c(space) }.unwrap()
    });
    let mut s = surface(e);
    // An empty layout: every panel in the tabs of one zone, the first shown.
    assert_eq!(s.texts(), ["Alpha", "×", "Beta", "×", "alpha body"]);

    // A click on a tab: the C state gets the layout.
    let beta = rect_of(&s, "Beta").center();
    for k in ["move", "down", "up"] {
        pointer(&mut s, k, beta);
    }
    assert!(s.texts().contains(&"beta body".to_string()));
    assert_eq!(LAYOUT.with(|l| l.borrow().clone()), "veka-dock 1\ntabs a b*\n");

    // A tab dragged to the left side: two zones.
    let from = rect_of(&s, "Alpha").center();
    pointer(&mut s, "move", from);
    pointer(&mut s, "down", from);
    for x in [60.0, 40.0, 20.0, 8.0] {
        pointer(&mut s, "move", Point::new(x, 200.0));
    }
    pointer(&mut s, "up", Point::new(8.0, 200.0));
    assert_eq!(
        LAYOUT.with(|l| l.borrow().clone()),
        "veka-dock 1\nsplit horizontal\n  0.5 tabs a*\n  0.5 tabs b*\n"
    );
    let texts = s.texts();
    assert!(
        texts.contains(&"alpha body".to_string()) && texts.contains(&"beta body".to_string()),
        "{texts:?}"
    );
    veka_app::plugins::shutdown();
}
