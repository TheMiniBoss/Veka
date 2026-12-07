//! Add-ons in a project: `import "@author/name"`, relative imports inside an add-on, activation in the
//! manifest, `veka.lock`, and the permissions of the system functions.

use std::fs;
use std::path::{Path, PathBuf};

use veka_project::{Layout, Project};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("veka-tooling-addons-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A project with a fireworks add-on in its `Addons/` folder.
fn project(name: &str, permissions: &str) -> (PathBuf, Project) {
    let dir = tmp(name);
    let mut p = Project::create(&dir, "App", Layout::Folder).unwrap();
    let addon = p.root().join("Addons/theminiboss/fireworks");
    write(
        &addon.join("addon.vk"),
        &format!(
            r#"{{ id: "theminiboss/fireworks", name: "Fireworks", version: "1.2.0", entry: "Sources/Fireworks.vk", permissions: [{permissions}] }}"#
        ),
    );
    write(
        &addon.join("Sources/Fireworks.vk"),
        "import \"Sources/Spark.vk\"\n\nview FireworksButton {\n    @Param var label: String = \"Go\"\n    @State var text: String = \"\"\n    VStack {\n        Button(label) { text = readFile(\"x\") }\n        Spark()\n    }\n}\n",
    );
    write(
        &addon.join("Sources/Spark.vk"),
        "view Spark {\n    Text(\"*\")\n}\n",
    );
    write(
        &p.resolve("Sources/App.vk"),
        "import \"@theminiboss/fireworks\" as Fw\n\nview App {\n    Fw.FireworksButton(label: \"Bravo\")\n}\n",
    );
    p.manifest.addons = vec![veka_project::Dependency {
        id: "theminiboss/fireworks".into(),
        version: veka_project::VersionReq::parse("^1.0").unwrap(),
    }];
    p.save().unwrap();
    (dir, p)
}

fn errors(file: &Path) -> Vec<String> {
    veka_tooling::check_file(file)
        .unwrap()
        .into_iter()
        .filter(|p| p.severity == veka_tooling::Severity::Error)
        .map(|p| p.message)
        .collect()
}

#[test]
fn an_activated_addon_is_imported() {
    let (dir, p) = project("ok", "\"files\"");
    let entry = p.resolve("Sources/App.vk");
    assert_eq!(errors(&entry), Vec::<String>::new());
    let report = veka_tooling::check_project(p.root()).unwrap();
    assert_eq!(report.errors(), 0, "{:?}", report.problems);
    // veka.lock keeps the exact version and the files' sha256.
    let lock = fs::read_to_string(p.lock_path()).unwrap();
    assert!(
        lock.contains("theminiboss/fireworks") && lock.contains("1.2.0"),
        "{lock}"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn an_undeclared_permission_is_refused() {
    let (dir, p) = project("perm", "");
    let e = errors(&p.resolve("Sources/App.vk"));
    assert!(
        e.iter()
            .any(|m| m.contains("readFile") && m.contains("permissions")),
        "{e:?}"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn an_addon_that_is_not_activated_says_so() {
    let (dir, mut p) = project("off", "\"files\"");
    p.manifest.addons.clear();
    p.save().unwrap();
    let e = errors(&p.resolve("Sources/App.vk"));
    assert!(e.iter().any(|m| m.contains("not activated")), "{e:?}");
    let _ = fs::remove_dir_all(dir);
}

/// A project that activates a plugin: `prefix.name(…)` is known to the check (read from `plugin.vk`,
/// without loading the library), and a plugin that is not installed is a problem of the manifest.
#[test]
fn plugin_functions_are_known() {
    let dir = tmp("plugins");
    let mut p = Project::create(&dir, "App", Layout::Folder).unwrap();
    write(
        &p.resolve("Sources/App.vk"),
        "view App {\n    Text(toolplug.greet(\"Ada\"))\n}\n",
    );
    write(
        &p.root().join("Plugins/veka/toolplug/plugin.vk"),
        r#"{ id: "veka/toolplug", name: "Tool", version: "1.0.0", abi: "1.0" }"#,
    );
    p.manifest.plugins = vec![veka_project::Dependency {
        id: "veka/toolplug".into(),
        version: veka_project::VersionReq::parse("^1.0").unwrap(),
    }];
    p.save().unwrap();
    assert_eq!(errors(&p.resolve("Sources/App.vk")), Vec::<String>::new());
    p.manifest.plugins.push(veka_project::Dependency {
        id: "veka/missing".into(),
        version: veka_project::VersionReq::parse("^1.0").unwrap(),
    });
    p.save().unwrap();
    let problems = veka_tooling::check_project(p.root()).unwrap().problems;
    assert!(
        problems
            .iter()
            .any(|x| x.message.contains("plugin `veka/missing`")),
        "{problems:?}"
    );
}
