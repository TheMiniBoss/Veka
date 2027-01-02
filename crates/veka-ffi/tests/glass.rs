//! The `veka/glass` plugin (`plugins/glass`), built and loaded like any plugin: its example, the glass that merges, the
//! settings, and what it becomes without transparency.
//!
//! One test: the user library (`VEKA_LIBRARY`) is set for the whole process.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use veka_app::{App, WindowDesc, plugins};
use veka_graphics::{BackdropEffect, BackdropShaderEffect, DrawCommand};
use veka_project::{Dependency, Layout, Project, VersionReq};
use veka_ui::prelude::*;

const PLUGIN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugins/glass");

const MORE: &str = r##"
view Settings {
    VStack {
        glass.Glass(tint: "#FF0000", cornerRadius: 12) { Text("Red") }
        glass.Glass(style: "clear") { Text("Clear") }
    }
}
view Wrong {
    glass.Glass(shape: "star") { Text("Star") }
}
"##;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("veka-ffi-glass-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// Builds `veka-plugin-glass` in its own target folder and gives its library.
fn build() -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    // target/<profile>/deps/glass-… → target/
    let target = exe.ancestors().nth(3).unwrap().join("plugin-test");
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let status = Command::new(cargo)
        .args(["build", "-q", "-p", "veka-plugin-glass", "--target-dir"])
        .arg(&target)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .status()
        .expect("cargo build");
    assert!(status.success(), "the glass plugin does not build");
    target.join("debug").join(format!(
        "{}veka_plugin_glass{}",
        std::env::consts::DLL_PREFIX,
        std::env::consts::DLL_SUFFIX
    ))
}

fn effects(s: &Surface) -> Vec<BackdropEffect> {
    s.draw_list()
        .commands
        .iter()
        .filter_map(|i| match i {
            DrawCommand::Backdrop { effect, .. } => Some(effect.clone()),
            _ => None,
        })
        .collect()
}

fn glasses(s: &Surface) -> Vec<BackdropShaderEffect> {
    effects(s)
        .into_iter()
        .filter_map(|e| match e {
            BackdropEffect::Shader(e) => Some(*e),
            _ => None,
        })
        .collect()
}

#[test]
fn glass_plugin() {
    // SAFETY: the only test of this file, before any thread reads the environment.
    unsafe { std::env::set_var("VEKA_LIBRARY", tmp("library")) };
    veka::install_plugin_views();
    let lib = build();

    let mut p = Project::create(&tmp("app"), "App", Layout::Folder).unwrap();
    let example = fs::read_to_string(Path::new(PLUGIN).join("example.vk")).unwrap();
    fs::write(p.resolve("Sources/App.vk"), example + MORE).unwrap();
    p.manifest.plugins = vec![Dependency {
        id: "veka/glass".into(),
        version: VersionReq::parse("^1.0").unwrap(),
    }];
    p.save().unwrap();
    let dir = p.root().join("Plugins/veka/glass");
    fs::create_dir_all(dir.join("bin")).unwrap();
    fs::copy(Path::new(PLUGIN).join("plugin.vk"), dir.join("plugin.vk")).unwrap();
    fs::copy(&lib, dir.join("bin").join(lib.file_name().unwrap())).unwrap();

    let program =
        App::new().window_vk_program(WindowDesc::new("App"), p.resolve("Sources/App.vk"), "GlassDemo");
    assert!(program.errors().is_empty(), "{:?}", program.errors());
    assert_eq!(plugins::loaded().len(), 1);
    let show = |view: &str| {
        let mut s = Surface::new(program.view(view));
        s.resize(Size::new(900.0, 560.0), 1.0);
        s.frame();
        s
    };

    // The liquid glass, the water, and the tabs: three shapes in a single glass.
    let mut s = show("GlassDemo");
    let shapes: Vec<usize> = glasses(&s).iter().map(|g| g.shapes.len()).collect();
    assert_eq!(shapes, [0, 0, 3], "{:?}", s.texts());
    assert!(
        effects(&s).iter().any(|e| matches!(e, BackdropEffect::Blur(_))),
        "the frosted glass"
    );
    let (regular, clear) = (&glasses(&s)[0], &glasses(&s)[1]);
    assert!(clear.blur < regular.blur);
    assert!(regular.interactive && !clear.interactive);
    s.set_reduce_transparency(true);
    s.frame();
    assert_eq!(glasses(&s).len(), 0, "solid without transparency");

    let g = glasses(&show("Settings"));
    assert_eq!(g[0].tint, Color::hex(0xFF0000));
    assert!(g[0].tint_amount > g[1].tint_amount);

    // A wrong setting says so, and the rest of the app stays.
    let texts = show("Wrong").texts().join(" ");
    assert!(texts.contains("`star`"), "{texts}");
}
