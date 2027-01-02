//! The Library without a window or a network: a catalogue and archives served from a local folder.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use veka::lang::Val;
use veka_hub::{INDEX_URL, Library, linked_package};
use veka_install::releases::sha256_file;
use veka_project::{Layout, Project, Version};

const FILES: &str = "https://theminiboss.github.io/Veka/library/files/";

struct Fixture {
    root: PathBuf,
    /// URL → local file served for it.
    served: Arc<Mutex<BTreeMap<String, PathBuf>>>,
    library: Library,
}

fn fixture(name: &str) -> Fixture {
    let root = std::env::temp_dir().join(format!("veka-library-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let served: Arc<Mutex<BTreeMap<String, PathBuf>>> = Default::default();
    let files = served.clone();
    let library = Library::new(
        Some(root.join("library")),
        root.join("downloads"),
        Arc::new(|| {}),
    )
    .with_fetcher(Arc::new(move |url: &str, dest: &Path| {
        let from = files
            .lock()
            .unwrap()
            .get(url)
            .cloned()
            .ok_or_else(|| format!("{url}: not reachable"))?;
        fs::copy(from, dest).map(|_| ()).map_err(|e| e.to_string())
    }));
    Fixture {
        root,
        served,
        library,
    }
}

/// An add-on archive `ada/<name>`, served at the website's files.
fn publish(f: &Fixture, name: &str, version: &str) -> serde_json::Value {
    publish_with(f, name, version, "")
}

/// [`publish`], with `more` fields in the manifest.
fn publish_with(f: &Fixture, name: &str, version: &str, more: &str) -> serde_json::Value {
    let zip_path = f.root.join(format!("{name}-{version}.zip"));
    let mut zip = zip::ZipWriter::new(fs::File::create(&zip_path).unwrap());
    let manifest =
        format!("{{ id: \"ada/{name}\", name: \"{name}\", version: \"{version}\", entry: \"a.vk\"{more} }}");
    for (file, text) in [("addon.vk", manifest.as_str()), ("a.vk", "view A {}")] {
        zip.start_file(file, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    let url = format!("{FILES}{name}-{version}.zip");
    f.served.lock().unwrap().insert(url.clone(), zip_path.clone());
    serde_json::json!({ "version": version, "url": url, "sha256": sha256_file(&zip_path).unwrap() })
}

fn serve_index(f: &Fixture, packages: &[serde_json::Value]) {
    let path = f.root.join("index.json");
    fs::write(&path, serde_json::json!({ "packages": packages }).to_string()).unwrap();
    f.served.lock().unwrap().insert(INDEX_URL.into(), path);
}

fn listing(name: &str, versions: &[serde_json::Value]) -> serde_json::Value {
    serde_json::json!({
        "id": format!("ada/{name}"), "kind": "addon", "name": name, "description": "d",
        "author": "Ada", "license": "MIT", "versions": versions,
    })
}

fn field(record: &Val, name: &str) -> Val {
    let Val::Record(fields) = record else {
        panic!("not a record: {record:?}")
    };
    fields
        .iter()
        .find(|(k, _)| &**k == name)
        .map(|(_, v)| v.clone())
        .unwrap_or_else(|| panic!("no field {name}"))
}

fn text(record: &Val, name: &str) -> String {
    match field(record, name) {
        Val::Str(s) => s.to_string(),
        v => format!("{v:?}"),
    }
}

fn flag(record: &Val, name: &str) -> bool {
    matches!(field(record, name), Val::Bool(true))
}

fn packages(f: &Fixture) -> Vec<Val> {
    match field(&f.library.state(&[]), "packages") {
        Val::Array(a) => a.to_vec(),
        v => panic!("{v:?}"),
    }
}

fn installed(f: &Fixture, id: &str) -> PathBuf {
    f.root.join("library/Addons").join(id)
}

#[test]
fn a_package_is_installed_updated_and_removed() {
    let f = fixture("install");
    let v1 = publish(&f, "sparks", "1.0.0");
    serve_index(&f, &[listing("sparks", std::slice::from_ref(&v1))]);
    f.library.refresh_now();
    assert_eq!(text(&f.library.state(&[]), "state"), "ready");
    assert_eq!(text(&packages(&f)[0], "installed"), "");

    f.library.install_now("ada/sparks", &[]).unwrap();
    let p = &packages(&f)[0];
    assert_eq!(text(p, "installed"), "1.0.0");
    assert!(!flag(p, "update"));
    assert!(installed(&f, "ada/sparks/1.0.0/addon.vk").is_file());
    assert_eq!(fs::read_dir(f.root.join("downloads")).unwrap().count(), 0);

    let v2 = publish(&f, "sparks", "1.1.0");
    serve_index(&f, &[listing("sparks", &[v1, v2])]);
    f.library.refresh_now();
    assert!(flag(&packages(&f)[0], "update"));
    f.library.install_now("ada/sparks", &[]).unwrap();
    assert_eq!(text(&packages(&f)[0], "installed"), "1.1.0");
    // The earlier version stays, for the projects locked to it.
    assert!(installed(&f, "ada/sparks/1.0.0/addon.vk").is_file());

    f.library.remove("ada/sparks").unwrap();
    assert_eq!(text(&packages(&f)[0], "installed"), "");
    assert!(!installed(&f, "ada/sparks").exists());
}

#[test]
fn a_damaged_or_different_download_installs_nothing() {
    let f = fixture("damaged");
    let mut v1 = publish(&f, "sparks", "1.0.0");
    v1["sha256"] = "0".repeat(64).into();
    // Another package than the one listed, with its own sum.
    let other = publish(&f, "other", "1.0.0");
    serve_index(&f, &[listing("sparks", &[v1]), listing("stars", &[other])]);
    f.library.refresh_now();
    let e = f.library.install_now("ada/sparks", &[]).unwrap_err();
    assert!(e.contains("sha256"), "{e}");
    let e = f.library.install_now("ada/stars", &[]).unwrap_err();
    assert!(e.contains("ada/other"), "{e}");
    assert!(!f.root.join("library").exists() || fs::read_dir(f.root.join("library")).unwrap().count() == 0);
}

#[test]
fn offline_the_installed_packages_stay_listed() {
    let f = fixture("offline");
    let v1 = publish(&f, "sparks", "1.0.0");
    serve_index(&f, &[listing("sparks", &[v1])]);
    f.library.refresh_now();
    f.library.install_now("ada/sparks", &[]).unwrap();

    f.served.lock().unwrap().remove(INDEX_URL);
    f.library.refresh_now();
    let state = f.library.state(&[]);
    assert_eq!(text(&state, "state"), "error");
    assert!(text(&state, "message").contains("not reachable"));
    assert_eq!(packages(&f).len(), 1);

    // A Veka that never reached the catalogue lists what is installed.
    let fresh = Library::new(
        Some(f.root.join("library")),
        f.root.join("downloads"),
        Arc::new(|| {}),
    );
    let Val::Array(list) = field(&fresh.state(&[]), "packages") else {
        panic!()
    };
    assert_eq!(text(&list[0], "id"), "ada/sparks");
    assert!(!flag(&list[0], "listed"));
}

#[test]
fn untrusted_addresses_and_newer_veka_versions_are_left_out() {
    let f = fixture("trust");
    let good = publish(&f, "sparks", "1.0.0");
    let mut elsewhere = good.clone();
    elsewhere["version"] = "2.0.0".into();
    elsewhere["url"] = "https://example.com/sparks.zip".into();
    let mut bad_id = listing("sparks", std::slice::from_ref(&good));
    bad_id["id"] = "../sparks".into();
    let mut newer = publish(&f, "future", "1.0.0");
    newer["veka"] = "^999.0".into();
    serve_index(
        &f,
        &[
            listing("sparks", &[good, elsewhere]),
            bad_id,
            listing("future", &[newer]),
        ],
    );
    f.library.refresh_now();
    let all = packages(&f);
    assert_eq!(all.len(), 2, "{all:?}");
    let sparks = all.iter().find(|p| text(p, "id") == "ada/sparks").unwrap();
    assert_eq!(text(sparks, "version"), "1.0.0");
    let future = all.iter().find(|p| text(p, "id") == "ada/future").unwrap();
    assert!(!flag(future, "compatible"));
    assert!(
        f.library
            .install_now("ada/future", &[])
            .unwrap_err()
            .contains("No installed version")
    );
}

/// Lyoka ships with Veka since it is official: a catalogue that still lists it offers nothing to install.
#[test]
fn a_plugin_that_became_official_is_not_offered() {
    let f = fixture("renamed");
    let mut lyoka = listing("lyoka", &[publish(&f, "lyoka", "0.2.0")]);
    lyoka["id"] = "theminiboss/lyoka".into();
    lyoka["kind"] = "plugin".into();
    serve_index(
        &f,
        &[lyoka, listing("fireworks", &[publish(&f, "fireworks", "1.0.0")])],
    );
    f.library.refresh_now();
    let Val::Array(packages) = field(&f.library.state(&[]), "packages") else {
        panic!("packages");
    };
    assert_eq!(packages.len(), 1);
}

#[test]
fn a_plugin_that_comes_with_veka_is_shown_with_nothing_to_install() {
    let f = fixture("bundled");
    let mut lyoka = listing(
        "lyoka",
        &[serde_json::json!({ "version": "0.2.2", "url": "", "sha256": "" })],
    );
    lyoka["id"] = "veka/lyoka".into();
    lyoka["kind"] = "plugin".into();
    lyoka["bundled"] = true.into();
    serve_index(&f, &[lyoka]);
    f.library.refresh_now();
    let p = &packages(&f)[0];
    assert_eq!(text(p, "id"), "veka/lyoka");
    assert_eq!(text(p, "version"), "0.2.2");
    assert!(flag(p, "bundled") && flag(p, "compatible") && !flag(p, "update"));
    assert!(
        f.library
            .install_now("veka/lyoka", &[])
            .unwrap_err()
            .contains("comes with Veka")
    );
}

#[test]
fn links_name_a_package_or_the_library() {
    assert_eq!(
        linked_package("veka://library/veka/fireworks").as_deref(),
        Some("veka/fireworks")
    );
    assert_eq!(
        linked_package("veka://library/veka/fireworks/").as_deref(),
        Some("veka/fireworks")
    );
    assert_eq!(linked_package("veka://library").as_deref(), Some(""));
    assert_eq!(linked_package("veka://library/").as_deref(), Some(""));
    for link in [
        "veka://library/../x",
        "veka://library/Veka/Fireworks",
        "veka://libraryveka/x",
        "veka://open/x",
        "C:/Projects/App.veka",
    ] {
        assert_eq!(linked_package(link), None, "{link}");
    }
}

/// Every official add-on of the registry, in a project, with the example of its README: it draws, in light and
/// with reduced motion, and then nothing moves any more.
#[test]
fn the_official_add_ons_work() {
    let f = fixture("official");
    let registry = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../registry/veka");
    let mut names: Vec<String> = fs::read_dir(&registry)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert!(names.len() >= 11, "{names:?}");
    let mut project = Project::create(&f.root, "App", Layout::Folder).unwrap();
    for name in &names {
        veka_project::packages::install(
            &registry.join(name),
            project.root(),
            veka_project::library::Source::Project,
        )
        .unwrap();
        project.manifest.addons.push(veka_project::Dependency {
            id: format!("veka/{name}"),
            version: veka_project::VersionReq::parse("^1.0").unwrap(),
        });
    }
    project.save().unwrap();
    for name in &names {
        let readme = fs::read_to_string(registry.join(name).join("README.md")).unwrap();
        let example = readme.split("```").nth(1).unwrap();
        let file = project.resolve("Sources/App.vk");
        fs::write(&file, example).unwrap();
        for reduce_motion in [false, true] {
            let loader = veka_project::loader_for_file(&file);
            let program =
                veka::lang::Program::with_loader(example, veka::charts::schema::schema(), move |path| {
                    loader.load(path)
                });
            let errors: Vec<String> = program.errors().iter().map(ToString::to_string).collect();
            assert!(errors.is_empty(), "{name}: {errors:?}");
            let mut surface = veka::ui::Surface::new(program.view("App"));
            surface.set_reduce_motion(reduce_motion);
            surface.resize(veka::prelude::Size::new(600.0, 500.0), 1.0);
            for i in 0..90u64 {
                surface.frame_at(veka::foundation::Instant::from_nanos(1 + i * 50_000_000));
            }
            assert_eq!(veka::lang::Program::take_runtime_error(), None, "{name}");
            // An error of a view is written in its place: `12:3: …`.
            let texts = surface.texts();
            assert!(!texts.iter().any(|t| is_error_text(t)), "{name}: {texts:?}");
            if reduce_motion {
                assert!(!surface.is_animating(), "{name} still moves");
            }
        }
    }
}

/// Two editors that need different versions of a plugin each get theirs, once.
#[test]
fn a_plugin_is_installed_for_the_editors_it_works_with() {
    let f = fixture("editors");
    let mut old = publish(&f, "sparks", "1.0.0");
    old["veka"] = "^0.100".into();
    let mut new = publish(&f, "sparks", "2.0.0");
    new["veka"] = "^0.118".into();
    serve_index(&f, &[listing("sparks", &[old, new])]);
    f.library.refresh_now();
    let editor = |minor: u64| (Version::new(0, minor, 0), format!("0.{minor}.0"));
    let row = |editors: &[(Version, String)]| match field(&f.library.state(editors), "packages") {
        Val::Array(a) => a[0].clone(),
        v => panic!("{v:?}"),
    };

    let editors = [editor(118), editor(110)];
    assert_eq!(text(&row(&editors), "editors"), "0.118.0");
    f.library.install_now("ada/sparks", &[editors[0].0]).unwrap();
    assert!(installed(&f, "ada/sparks/2.0.0").is_dir() && !installed(&f, "ada/sparks/1.0.0").exists());
    assert!(!flag(&row(&editors), "update"));

    // An older editor joins: its version is missing.
    let editors = [editor(118), editor(100)];
    assert!(flag(&row(&editors), "update"));
    f.library
        .install_now("ada/sparks", &editors.clone().map(|e| e.0))
        .unwrap();
    assert!(installed(&f, "ada/sparks/1.0.0").is_dir());
    assert!(!flag(&row(&editors), "update"));

    let none = [editor(50)];
    assert!(!flag(&row(&none), "compatible"));
    assert!(f.library.install_now("ada/sparks", &[none[0].0]).is_err());
}

/// An add-on goes into the project, once the person accepted what it asks for.
#[test]
fn an_add_on_is_added_to_a_project_with_its_permissions() {
    let f = fixture("add");
    let version = publish_with(&f, "sparks", "1.0.0", ", permissions: [\"files\"]");
    serve_index(&f, &[listing("sparks", &[version])]);
    f.library.refresh_now();
    let project = Project::create(&f.root, "App", Layout::Folder).unwrap();
    let root = project.root();
    let veka = Version::veka();
    let ask = || field(&f.library.state(&[]), "ask");
    let added = || text(&f.library.in_project("ada/sparks", root, veka), "added");

    f.library.add_now("ada/sparks", root, veka, &[]).unwrap();
    assert_eq!(text(&ask(), "permissions"), "files");
    assert_eq!(added(), "", "nothing before the answer");
    f.library.answer(false);
    assert_eq!(text(&ask(), "id"), "");
    assert_eq!(added(), "");

    f.library
        .add_now("ada/sparks", root, veka, &["files".to_string()])
        .unwrap();
    assert_eq!(added(), "1.0.0");
    assert!(root.join("Addons/ada/sparks/1.0.0/addon.vk").is_file());
    assert!(!installed(&f, "ada/sparks").exists(), "only in the project");

    let v2 = publish(&f, "sparks", "1.1.0");
    serve_index(&f, &[listing("sparks", &[v2])]);
    f.library.refresh_now();
    assert!(flag(&f.library.in_project("ada/sparks", root, veka), "update"));
    f.library.add_now("ada/sparks", root, veka, &[]).unwrap();
    assert_eq!(added(), "1.1.0");
}

/// An error of a view, written in its place: `12:3: …`.
fn is_error_text(t: &str) -> bool {
    let mut parts = t.splitn(3, ':');
    let number = |p: Option<&str>| p.is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    number(parts.next()) && number(parts.next()) && parts.next().is_some_and(|m| m.starts_with(' '))
}
