//! Plugins in a C host (`veka_plugin_load`, `veka_plugins_load`, `veka_plugin_view`): the example plugin in
//! Rust is loaded from its package, its views are used from a `.vk` loaded by the host and directly from C,
//! with a C state (`veka_state_value`).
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
    let d = std::env::temp_dir().join(format!("veka-ffi-c-host-{name}-{}", std::process::id()));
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

/// Builds `veka-plugin-hello` and gives its package folder (`plugin.vk` and `bin/`) in `dir`.
fn hello_package(dir: &Path) -> PathBuf {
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
        .args(["build", "-q", "-p", "veka-plugin-hello", "--target-dir"])
        .arg(&target)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .status()
        .expect("cargo build");
    assert!(status.success(), "the example plugin does not build");
    let lib = target.join("debug").join(lib_name("veka_plugin_hello"));
    let package = dir.join("veka").join("hello");
    fs::create_dir_all(package.join("bin")).unwrap();
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/plugin-rust/plugin.vk"),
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

fn click(s: &mut Surface, text: &str) {
    let r = s
        .rects_of("Text")
        .into_iter()
        .zip(s.texts())
        .find(|(_, t)| t == text)
        .map(|(r, _)| r)
        .unwrap_or_else(|| panic!("`{text}` not shown: {:?}", s.texts()));
    let p = r.center();
    for e in [
        InputEvent::PointerMoved { position: p },
        InputEvent::PointerDown {
            position: p,
            button: PointerButton::Primary,
        },
        InputEvent::PointerUp {
            position: p,
            button: PointerButton::Primary,
        },
    ] {
        s.handle(e);
        s.frame();
    }
}

#[test]
fn plugins_in_a_c_host() {
    let library = tmp("library");
    // SAFETY: the only test of this file, before any thread reads the environment.
    unsafe { std::env::set_var("VEKA_LIBRARY", &library) };
    let plugins = tmp("plugins");
    let package = hello_package(&plugins);

    // Errors: a folder without plugin.vk, a missing folder.
    let empty = tmp("empty");
    // SAFETY: C strings.
    assert_eq!(
        unsafe { veka_plugin_load(c(empty.to_str().unwrap()).as_ptr()) },
        -1
    );
    assert!(last_error().contains("no plugin.vk"), "{}", last_error());
    assert_eq!(unsafe { veka_plugins_load(c("/no/such/folder").as_ptr()) }, -1);
    assert!(last_error().contains("not a folder"), "{}", last_error());

    // The folder of the plugins: every package in it.
    assert_eq!(
        unsafe { veka_plugins_load(c(plugins.to_str().unwrap()).as_ptr()) },
        0,
        "{}",
        last_error()
    );
    // Loaded once: the same package again does nothing.
    assert_eq!(
        unsafe { veka_plugin_load(c(package.to_str().unwrap()).as_ptr()) },
        0,
        "{}",
        last_error()
    );

    // In a `.vk` loaded by the host.
    let src = c("view V {\n    hello.Card(title: \"From C\") {\n        Text(\"child\")\n    }\n}\n");
    // SAFETY: C strings, objects of Veka.
    let vk = unsafe { veka_vk_load(src.as_ptr()) };
    assert!(!vk.is_null(), "{}", last_error());
    let e = unsafe { element_from_c(veka_vk_view(vk, c("V").as_ptr())) }.unwrap();
    assert_eq!(surface(e).texts(), ["From C", "child"]);
    unsafe { veka_vk_free(vk) };

    // Directly from C, with a C state: the plugin's button changes it.
    let e = component(|| {
        let count = veka_state_new_int(std::ptr::null_mut(), 5);
        let params = [VekaParam {
            name: c"value".as_ptr(),
            value: veka_state_value(count, VekaStateKind::Int),
        }];
        // SAFETY: a parameter array; no children.
        let view =
            unsafe { veka_plugin_view(c"hello.Counter".as_ptr(), params.as_ptr(), 1, std::ptr::null(), 0) };
        let label = format!("C state {}", veka_state_get_int(std::ptr::null_mut(), count));
        let text = c(&label);
        // SAFETY: elements of Veka, consumed by the stack.
        let items = [view, unsafe { veka_text(text.as_ptr()) }];
        unsafe { element_from_c(veka_vstack(0.0, items.as_ptr(), 2)) }.unwrap()
    });
    let mut s = surface(e);
    assert_eq!(s.texts(), ["Count: 5", "+1", "C state 5"]);
    click(&mut s, "+1");
    assert_eq!(s.texts(), ["Count: 6", "+1", "C state 6"]);

    // A text and children from C.
    let title = veka_string(c"Title".as_ptr());
    let child = unsafe { veka_text(c"kid".as_ptr()) };
    let params = [VekaParam {
        name: c"title".as_ptr(),
        value: title,
    }];
    let view = unsafe { veka_plugin_view(c"hello.Card".as_ptr(), params.as_ptr(), 1, &child, 1) };
    let e = unsafe { element_from_c(view) }.unwrap();
    assert_eq!(surface(e).texts(), ["Title", "kid"]);

    // An unknown view.
    let none = unsafe { veka_plugin_view(c"hello.Nope".as_ptr(), std::ptr::null(), 0, std::ptr::null(), 0) };
    assert!(none.is_null());
    assert!(
        last_error().contains("no loaded plugin has the view `hello.Nope`"),
        "{}",
        last_error()
    );
    veka_app::plugins::shutdown();
}
