//! Plugins: the example plugin in Rust (`examples/plugin-rust`) is built, put in a project, loaded, and
//! its functions are called from a `.vk`. Also: an `abi` that does not fit, a missing library, the safe
//! mode, and the C example when CI built it (`VEKA_TEST_C_PLUGIN`).
//!
//! One test: the user library (`VEKA_LIBRARY`) is set for the whole process.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use veka_app::plugins;
use veka_app::{App, WindowDesc};
use veka_project::{Dependency, Layout, Project, VersionReq};
use veka_ui::prelude::*;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("veka-app-plugins-{name}-{}", std::process::id()));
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

/// Builds `veka-plugin-hello` in its own target folder (no wait on the one of this test) and gives its
/// library.
fn build_hello() -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    // target/<profile>/deps/plugins-… → target/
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
    assert!(lib.is_file(), "{} not found", lib.display());
    lib
}

/// A project that activates `id` (its `.vk` is `source`).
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

/// Copies the package of a plugin (`plugin.vk` and its library) into the project.
fn install(p: &Project, id: &str, manifest: &str, lib: Option<&Path>) -> PathBuf {
    let dir = p.root().join("Plugins").join(id);
    write(&dir.join("plugin.vk"), manifest);
    if let Some(lib) = lib {
        fs::create_dir_all(dir.join("bin")).unwrap();
        fs::copy(lib, dir.join("bin").join(lib.file_name().unwrap())).unwrap();
    }
    dir
}

fn texts(app_program: &veka_lang::Program, view: &str) -> Vec<String> {
    let mut s = Surface::new(app_program.view(view));
    s.resize(Size::new(600.0, 400.0), 1.0);
    s.frame();
    s.texts()
}

const HELLO_VK: &str = "view App {\n    VStack {\n        Text(hello.greet(\"Ada\"))\n        Text(\"\\(hello.sum([1, 2, 3.5]))\")\n        Text(\"\\(hello.stats([1, 2, 3]).mean)\")\n        Text(\"\\(hello.stats([]).count)\")\n    }\n}\nview Bad {\n    Text(hello.greet(3))\n}\n";

fn hello_manifest(abi: &str) -> String {
    format!(
        r#"{{ id: "veka/hello", name: "Hello", version: "1.0.0", abi: "{abi}", kind: "runtime",
            binaries: {{ windows: "bin/veka_plugin_hello.dll", macos: "bin/libveka_plugin_hello.dylib", linux: "bin/libveka_plugin_hello.so" }} }}"#
    )
}

#[test]
fn plugins() {
    let library = tmp("library");
    // SAFETY: the only test of this file, before any thread reads the environment.
    unsafe { std::env::set_var("VEKA_LIBRARY", &library) };
    let lib = build_hello();

    // Safe mode: Veka stopped while loading a plugin last time → it is not loaded in this process.
    write(&library.join("plugin-loading.txt"), "veka/crashy\n");
    let p = project("crashy", "veka/crashy", "view App {\n    Text(\"x\")\n}\n");
    install(
        &p,
        "veka/crashy",
        &hello_manifest("1.0").replace("veka/hello", "veka/crashy"),
        Some(&lib),
    );
    let r = plugins::load_for_project(&p);
    assert!(
        r.errors[0].contains("Veka stopped while loading Hello 1.0.0"),
        "{:?}",
        r.errors
    );
    assert!(!library.join("plugin-loading.txt").exists());

    // An interface this Veka does not have: refused before the library is loaded (there is none).
    let p = project("abi", "veka/hello", HELLO_VK);
    install(&p, "veka/hello", &hello_manifest("2.0"), None);
    let r = plugins::load_for_project(&p);
    assert!(r.loaded.is_empty());
    assert!(
        r.errors[0]
            .contains("Hello 1.0.0 was built for a newer Veka (plugin interface 2.0, this Veka has 1.2)"),
        "{:?}",
        r.errors
    );
    install(&p, "veka/hello", &hello_manifest("1.0"), None);
    let r = plugins::load_for_project(&p);
    assert!(r.errors[0].contains("was not found"), "{:?}", r.errors);

    let p = project("hello", "veka/hello", HELLO_VK);
    install(&p, "veka/hello", &hello_manifest("1.0"), Some(&lib));
    // Loaded through the window of a `.vk` of the project; the safe mode file is gone after.
    let mut app = App::new();
    let program = app.window_vk_program(WindowDesc::new("App"), p.resolve("Sources/App.vk"), "App");
    assert!(program.errors().is_empty(), "{:?}", program.errors());
    assert_eq!(plugins::loaded().len(), 1);
    assert!(!library.join("plugin-loading.txt").exists());
    assert_eq!(texts(&program, "App"), ["Hello, Ada!", "6.5", "2.0", "0"]);
    let bad = texts(&program, "Bad");
    assert!(
        bad.iter()
            .any(|t| t.contains("`hello.greet` : greet(name): one text expected")),
        "{bad:?}"
    );
    // veka.lock keeps its version and its files.
    let lock = fs::read_to_string(p.lock_path()).unwrap();
    assert!(
        lock.contains("plugins: [\n        { id: \"veka/hello\", version: \"1.0.0\", sha256: \""),
        "{lock}"
    );

    // A previewed file (the editor's `VkPreview`) calls them too, and nothing else of the host.
    let mut editor = App::new();
    let preview = editor.window_vk_source(
        WindowDesc::new("Editor"),
        "view Editor {\n    VkPreview(source: model.code, view: \"P\")\n}\n",
        "Editor",
    );
    preview.set_model(veka_app::Val::record([(
        "code",
        veka_app::Val::from("view P {\n    Text(hello.greet(\"Preview\"))\n}\n"),
    )]));
    let shown = texts(&preview, "Editor");
    assert_eq!(shown, ["Hello, Preview!"]);
    preview.set_model(veka_app::Val::record([(
        "code",
        veka_app::Val::from("view P {\n    Text(readFile(\"x\"))\n}\n"),
    )]));
    let shown = texts(&preview, "Editor");
    assert!(
        shown
            .iter()
            .any(|t| t.contains("`readFile` : non pris en charge")),
        "{shown:?}"
    );

    // Loaded once per process: a second project with the same copy does not load it again.
    assert!(plugins::load_for_project(&p).loaded.is_empty());

    // The C example, when CI built it (`examples/plugin-c`).
    if let Some(dir) = std::env::var_os("VEKA_TEST_C_PLUGIN") {
        let c = project(
            "c",
            "veka/hello-c",
            "view App {\n    VStack {\n        Text(hello_c.greet(\"Ada\"))\n        Text(\"\\(hello_c.add(2, 3.5))\")\n        Text(\"\\(hello_c.range(3))\")\n    }\n}\n",
        );
        copy_dir(Path::new(&dir), &c.root().join("Plugins/veka/hello-c"));
        let r = plugins::load_for_project(&c);
        assert!(r.errors.is_empty(), "{:?}", r.errors);
        let program =
            App::new().window_vk_program(WindowDesc::new("App"), c.resolve("Sources/App.vk"), "App");
        assert!(program.errors().is_empty(), "{:?}", program.errors());
        assert_eq!(texts(&program, "App"), ["Hello from C, Ada!", "5.5", "[0, 1, 2]"]);
    }
    plugins::shutdown();
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap().filter_map(Result::ok) {
        let p = e.path();
        if p.is_dir() {
            copy_dir(&p, &to.join(e.file_name()));
        } else {
            fs::copy(&p, to.join(e.file_name())).unwrap();
        }
    }
}
