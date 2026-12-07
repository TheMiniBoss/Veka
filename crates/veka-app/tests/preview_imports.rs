//! A `.vk` embedded in the executable (the editor) previews a project's file with `VkPreview(folder: …)`:
//! the file's imports are read from the project, `import "@author/name"` from its add-ons.

use std::fs;
use std::path::Path;

use veka_app::{App, Val, WindowDesc};
use veka_project::{Dependency, Layout, Project, VersionReq};
use veka_ui::prelude::*;

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn previewed_files_import_from_their_project() {
    let d = std::env::temp_dir().join(format!("veka-app-preview-imports-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    let mut p = Project::create(&d, "App", Layout::Folder).unwrap();
    write(
        &p.root().join("Addons/tmb/fireworks/addon.vk"),
        r#"{ id: "tmb/fireworks", name: "Fireworks", version: "1.0.0", entry: "Main.vk" }"#,
    );
    write(
        &p.root().join("Addons/tmb/fireworks/Main.vk"),
        "view Fireworks {\n    Text(\"*fireworks*\")\n}\n",
    );
    write(
        &p.resolve("Sources/Card.vk"),
        "view Card {\n    Text(\"card\")\n}\n",
    );
    p.manifest.addons = vec![Dependency {
        id: "tmb/fireworks".into(),
        version: VersionReq::parse("^1.0").unwrap(),
    }];
    p.save().unwrap();
    let code = "import \"@tmb/fireworks\" as F\nimport \"Card.vk\"\n\nview App {\n    VStack {\n        F.Fireworks()\n        Card()\n    }\n}\n";
    let folder = p.root().join("Sources").to_string_lossy().replace('\\', "/");

    let mut app = App::new();
    let program = app.window_vk_source(
        WindowDesc::new("Editor"),
        "view Editor {\n    VkPreview(source: model.code, view: \"App\", folder: model.folder)\n}\n",
        "Editor",
    );
    program.set_model(Val::record([
        ("code", Val::from(code)),
        ("folder", Val::from(folder.as_str())),
    ]));
    let mut s = Surface::new(program.view("Editor"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    let texts = s.texts();
    assert!(
        texts.contains(&"*fireworks*".to_string()) && texts.contains(&"card".to_string()),
        "{texts:?}"
    );
}
