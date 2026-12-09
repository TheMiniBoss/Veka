//! The "editor" example of the `veka/dock` plugin, in Rust: `cargo build -p veka-plugin-dock` then
//! `cargo run -p veka-ffi --example dock_editor`. `-- vk` runs the same editor written in `.vk`
//! (`dock_editor.vk`); in C it is `examples/c/dock_editor.c`.
//!
//! Drag a tab onto a side or the middle of a zone, double-click a tab to put its panel in its own window
//! (double-click that window's bar to dock it back), close a panel with ×. The layout is saved in
//! `dock_editor_layout.txt` and restored at the next launch.

use std::path::{Path, PathBuf};

use veka::{Val, load_plugin, plugin_call, plugin_state, plugin_view};
use veka_app::{App, WindowDesc};
use veka_ui::VStack;
use veka_ui::prelude::*;

const LAYOUT_FILE: &str = "dock_editor_layout.txt";
const DEFAULT_LAYOUT: &str = "veka-dock 1\nsplit horizontal\n  0.22 tabs scene* assets\n  0.56 split vertical\n    0.72 tabs viewport*\n    0.28 tabs console*\n  0.22 tabs inspector*\n";

fn lib_name(stem: &str) -> String {
    if cfg!(windows) {
        format!("{stem}.dll")
    } else if cfg!(target_os = "macos") {
        format!("lib{stem}.dylib")
    } else {
        format!("lib{stem}.so")
    }
}

/// The plugin as a package (`plugin.vk` + `bin/<library>`), from the library `cargo build -p
/// veka-plugin-dock` leaves in `target/<profile>/`, next to the folder of this example.
fn dock_package() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // target/<profile>/examples/dock_editor → target/<profile>/
    let profile = exe.parent().and_then(Path::parent).ok_or("no target folder")?;
    let lib = profile.join(lib_name("veka_plugin_dock"));
    if !lib.is_file() {
        return Err(format!(
            "{} not found: build it first with `cargo build -p veka-plugin-dock`",
            lib.display()
        ));
    }
    let dir = std::env::temp_dir().join(format!("veka-dock-editor-{}", std::process::id()));
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("plugin.vk"),
        include_str!("../../../plugins/dock/plugin.vk"),
    )
    .map_err(|e| e.to_string())?;
    std::fs::copy(&lib, bin.join(lib.file_name().unwrap())).map_err(|e| e.to_string())?;
    Ok(dir)
}

fn panel(id: &str, title: &str, closable: bool, content: Element) -> Element {
    let mut args = vec![("id", Val::from(id)), ("title", Val::from(title))];
    if !closable {
        args.push(("closable", Val::Bool(false)));
    }
    plugin_view("dock.Panel", args, vec![content]).unwrap_or_else(Text)
}

fn lines(texts: &[&str]) -> Element {
    let mut children: Vec<Element> = texts.iter().map(|t| Text(*t)).collect();
    children.push(Spacer());
    stack_aligned(Axis::Vertical, Alignment::Leading, Some(4.0), children).padding(8)
}

fn editor() -> impl View {
    let layout = State::new(std::fs::read_to_string(LAYOUT_FILE).unwrap_or_else(|_| DEFAULT_LAYOUT.into()));
    // The layout changed (a drag, a close, a window moved…): saved for the next launch.
    let saved = State::new(String::new());
    if layout.get() != saved.get() {
        let _ = std::fs::write(LAYOUT_FILE, layout.get());
        saved.set(layout.get());
    }

    let mut toolbar = vec![Text("Editor").font(Font::Headline), Spacer()];
    // The closed panels, from the layout: a button shows each one again.
    for id in hidden(&layout.get()) {
        let l = layout;
        let shown = id.clone();
        toolbar.push(Button(format!("Show {id}"), move || {
            l.set(show(&l.get(), &shown));
        }));
    }
    let l = layout;
    toolbar.push(Button("Reset layout", move || l.set(DEFAULT_LAYOUT.into())));

    let panels = vec![
        panel(
            "scene",
            "Scene",
            true,
            lines(&["World", "  Camera", "  Light", "  Player"]),
        ),
        panel(
            "assets",
            "Assets",
            true,
            Text("textures/  models/  sounds/").padding(8),
        ),
        panel(
            "viewport",
            "Viewport",
            false,
            Rectangle().fill(Color::rgb(0.12, 0.14, 0.18)),
        ),
        panel(
            "console",
            "Console",
            true,
            Text("Ready.").font(Font::Caption).padding(8),
        ),
        panel(
            "inspector",
            "Inspector",
            true,
            lines(&["Player", "Position  0, 0, 0", "Speed  4.5"]),
        ),
    ];
    let space =
        plugin_view("dock.Space", vec![("layout", plugin_state(&layout))], panels).unwrap_or_else(Text);

    VStack![spacing: 0;
        stack(Axis::Horizontal, Some(8.0), toolbar).padding(8),
        space,
    ]
}

/// The ids of the closed panels (`dock.hidden(layout)` in `.vk`).
fn hidden(layout: &str) -> Vec<String> {
    match plugin_call("dock.hidden", vec![Val::from(layout)]) {
        Ok(Val::Array(ids)) => ids
            .iter()
            .filter_map(|v| match v {
                Val::Str(s) => Some(s.to_string()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The layout with the closed panel `id` back (`dock.show(layout, id)` in `.vk`).
fn show(layout: &str, id: &str) -> String {
    match plugin_call("dock.show", vec![Val::from(layout), Val::from(id)]) {
        Ok(Val::Str(s)) => s.to_string(),
        _ => layout.into(),
    }
}

fn main() {
    let result = dock_package().and_then(|dir| load_plugin(&dir));
    if let Err(e) = result {
        eprintln!("Veka: {e}");
        std::process::exit(1);
    }
    let desc = WindowDesc::new("Editor").size(Size::new(1100.0, 700.0));
    let app = if std::env::args().nth(1).as_deref() == Some("vk") {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/dock_editor.vk");
        App::new().window_vk_with(desc, file, "Editor")
    } else {
        App::new().window_with(desc, editor)
    };
    if let Err(e) = app.run() {
        eprintln!("Veka: {e}");
        std::process::exit(1);
    }
}
