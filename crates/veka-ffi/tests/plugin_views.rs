//! The views of plugins (plugin interface 1.1): the example plugin in Rust (`examples/plugin-rust`) is
//! built and loaded, and its views are written in a `.vk` (`hello.Card(title:) { … }`,
//! `hello.Counter(value: $n)`), with their labels, children and `$state`. Also the C example
//! (`examples/plugin-c`) when CI built it (`VEKA_TEST_C_PLUGIN`).
//!
//! One test: the user library (`VEKA_LIBRARY`) is set for the whole process.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use veka_app::{App, WindowDesc, plugins};
use veka_project::{Dependency, Layout, Project, VersionReq};
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("veka-ffi-views-{name}-{}", std::process::id()));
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

/// Builds `veka-plugin-hello` in its own target folder and gives its library.
fn build_hello() -> PathBuf {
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

/// Clicks the text `text`.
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

const APP_VK: &str = r#"view App {
    @State var count = 2
    VStack {
        hello.Card(title: "Notes") {
            Text("first")
            Text("second")
        }
        hello.Counter(value: $count)
        Text("state \(count)")
    }
}
view Bad {
    hello.Card(title: 3)
}
view Missing {
    hello.Nope()
}
view Nested {
    hello.Outline {
        hello.Card(title: "Entity") {
            hello.Card(title: "Model") {
                hello.Card(title: "Material")
            }
            Text("leaf")
        }
        hello.Counter(value: 1)
    }
}
view Where {
    hello.Folder()
}
view Gpu {
    @State var on = true
    @State var n = 0
    VStack {
        if on {
            hello.Gpu()
        }
        Text("Again \(n)").onTapGesture { n += 1 }
        Text("Hide").onTapGesture { on = false }
    }
}
view Counts {
    Text("\(hello.gpuDrawings().made) \(hello.gpuDrawings().dropped)")
}
view Editor {
    @State var code = "view Doc {\n    hello.Card(title: \"Notes\")\n}\n"
    @State var selection = [15, 15]
    VStack {
        TextEditor(text: $code)
            .windowUndo()
            .editorDocument(text: $code, selection: $selection, path: "Doc.vk", project: "")
            .frame(height: 60)
        VkPreview(source: code, view: "Doc")
        PluginView(name: "hello.Inspector")
    }
}
"#;

#[test]
fn plugin_views() {
    let library = tmp("library");
    // SAFETY: the only test of this file, before any thread reads the environment.
    unsafe { std::env::set_var("VEKA_LIBRARY", &library) };
    veka::install_plugin_views();
    // As Veka Editor does: the plugin registers its panel.
    plugins::set_editor(true);
    let lib = build_hello();

    let p = project("hello", "veka/hello", APP_VK);
    let dir = p.root().join("Plugins/veka/hello");
    write(
        &dir.join("plugin.vk"),
        &fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/plugin-rust/plugin.vk"),
        )
        .unwrap(),
    );
    fs::create_dir_all(dir.join("bin")).unwrap();
    fs::copy(&lib, dir.join("bin").join(lib.file_name().unwrap())).unwrap();

    let program = App::new().window_vk_program(WindowDesc::new("App"), p.resolve("Sources/App.vk"), "App");
    assert!(program.errors().is_empty(), "{:?}", program.errors());
    assert_eq!(plugins::loaded().len(), 1);

    // Labels and children: the title, then the two children of the block.
    let mut s = surface(&program, "App");
    assert_eq!(
        s.texts(),
        ["Notes", "first", "second", "Count: 2", "+1", "state 2"]
    );

    // The `$state`: the plugin's button changes it, and the view and the file see the new value.
    click(&mut s, "+1");
    assert_eq!(s.texts()[3..], ["Count: 3", "+1", "state 3"]);
    click(&mut s, "+1");
    assert_eq!(s.texts()[3..], ["Count: 4", "+1", "state 4"]);

    // A view that fails shows its error where it is written; an unknown view is an error of the file.
    let bad = surface(&program, "Bad").texts();
    assert!(
        bad.iter()
            .any(|t| t.contains("`hello.Card` : Card(title:): a text expected")),
        "{bad:?}"
    );
    let missing = surface(&program, "Missing").texts();
    assert!(
        missing
            .iter()
            .any(|t| t.contains("le plugin `hello` n'a pas de vue `Nope`")),
        "{missing:?}"
    );

    // Interface 1.3: the declarations of the block at every depth, with their evaluated arguments, without
    // building them; `?` for a child that is not a view of a plugin.
    assert_eq!(
        surface(&program, "Nested").texts(),
        [
            "hello.Card title: Entity",
            "  hello.Card title: Model",
            "    hello.Card title: Material",
            "  ?",
            "hello.Counter value: 1",
        ]
    );
    // The folder of the `.vk` that wrote the view, and the root of its project.
    let sources = p.resolve("Sources");
    assert_eq!(
        surface(&program, "Where").texts(),
        [
            format!("source: {}", sources.display()),
            format!("project: {}", p.root().display()),
        ]
    );

    // Interface 1.4: a GPU view keeps its first drawing; one given again is dropped at once, and the
    // kept one when the view goes.
    let counts = || surface(&program, "Counts").texts();
    let mut s = surface(&program, "Gpu");
    assert_eq!(s.texts(), ["GPU", "Again 0", "Hide"]);
    assert_eq!(counts(), ["1 0"]);
    click(&mut s, "Again 0");
    assert_eq!(s.texts(), ["GPU", "Again 1", "Hide"]);
    assert_eq!(counts(), ["2 1"]);
    click(&mut s, "Hide");
    assert_eq!(s.texts(), ["Again 1", "Hide"]);
    assert_eq!(counts(), ["2 2"]);

    // Interface 1.5, the acceptance of Veka Editor's panels: the inspector reads the view selected in the
    // code, and its button writes a new title: the code and the preview change in one step, and one Undo
    // takes both back.
    let mut s = surface(&program, "Editor");
    let t = s.texts();
    assert!(
        t.contains(&"hello.Card".to_string()) && t.contains(&"title: \"Notes\"".to_string()),
        "{t:?}"
    );
    assert!(t.contains(&"Notes".to_string()), "{t:?}");
    click(&mut s, "Rename");
    let t = s.texts();
    assert!(t.contains(&"Renamed".to_string()), "{t:?}");
    assert!(t.contains(&"title: \"Renamed\"".to_string()), "{t:?}");
    let undo = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };
    s.handle(InputEvent::Key {
        key: KeyEquivalent::Character('z'),
        modifiers: undo,
        pressed: true,
        repeat: false,
    });
    s.frame();
    s.frame();
    let t = s.texts();
    assert!(
        t.contains(&"Notes".to_string()) && !t.contains(&"Renamed".to_string()),
        "{t:?}"
    );
    assert!(t.contains(&"title: \"Notes\"".to_string()), "{t:?}");

    // The C example, when CI built it (`examples/plugin-c`).
    if let Some(c_dir) = std::env::var_os("VEKA_TEST_C_PLUGIN") {
        let c = project(
            "c",
            "veka/hello-c",
            "view App {\n    @State var on = false\n    hello_c.Badge(label: \"C\", on: $on) {\n        Text(\"inside\")\n    }\n}\n",
        );
        copy_dir(Path::new(&c_dir), &c.root().join("Plugins/veka/hello-c"));
        let r = plugins::load_for_project(&c);
        assert!(r.errors.is_empty(), "{:?}", r.errors);
        let program =
            App::new().window_vk_program(WindowDesc::new("App"), c.resolve("Sources/App.vk"), "App");
        assert!(program.errors().is_empty(), "{:?}", program.errors());
        let mut s = surface(&program, "App");
        assert_eq!(s.texts(), ["C: off", "inside", "Switch"]);
        click(&mut s, "Switch");
        assert_eq!(s.texts(), ["C: on", "inside", "Switch"]);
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
