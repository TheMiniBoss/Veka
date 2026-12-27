//! Veka's actions and pages, without a window: a temporary data folder, a launcher that records what it
//! would start, and Releases served from local files.

use std::cell::RefCell;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use veka::lang::{Program, System, Val};
use veka::prelude::Size;
use veka::ui::{
    Locale, StringCatalog, Surface, add_string_catalog, clear_string_catalogs, set_system_locale,
};
use veka_hub::{AURORA_VK, Check, HUB_VIEW, HUB_VK, Hub, LAUNCH_VIEW, Library, OPENING_VK, STRINGS};
use veka_install::installs::{Part, Store, editor_exe};
use veka_install::projects;
use veka_install::releases::{Release, Version, sha256_file};
use veka_project::{Layout, Project};

type Launches = Rc<RefCell<Vec<(PathBuf, PathBuf)>>>;

struct Fixture {
    data: PathBuf,
    work: PathBuf,
    launches: Launches,
    hub: Hub,
}

fn fixture(name: &str) -> Fixture {
    let root = std::env::temp_dir().join(format!("veka-hub-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let (data, work) = (root.join("data"), root.join("work"));
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(&work).unwrap();
    let launches: Launches = Default::default();
    let seen = launches.clone();
    // Never the user's own library.
    let library = Library::new(
        Some(root.join("library")),
        data.join("Downloads"),
        Arc::new(|| {}),
    );
    let hub = Hub::new(data.clone(), || {})
        .with_library(library)
        .with_launcher(Rc::new(move |exe: &Path, project: &Path| {
            seen.borrow_mut().push((exe.to_path_buf(), project.to_path_buf()));
            Ok(())
        }));
    Fixture {
        data,
        work,
        launches,
        hub,
    }
}

fn v(id: &str) -> Version {
    Version::from_id(id).unwrap()
}

/// An editor archive, as a Release holds one.
fn archive(path: &Path) {
    let exe = editor_exe(Path::new(""));
    let mut zip = zip::ZipWriter::new(fs::File::create(path).unwrap());
    zip.start_file(
        exe.to_string_lossy().replace('\\', "/"),
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    zip.write_all(b"editor").unwrap();
    zip.finish().unwrap();
}

fn install(f: &Fixture, id: &str) {
    let zip = f.work.join(format!("{id}.zip"));
    archive(&zip);
    Store::new(&f.data).install(&zip, v(id), None).unwrap();
}

fn editor(f: &Fixture, id: &str) -> PathBuf {
    Store::new(&f.data).get(id).unwrap().exe()
}

fn file_url(path: &Path) -> String {
    let p = path.to_string_lossy().replace('\\', "/");
    format!("file:///{}", p.trim_start_matches('/'))
}

/// A Release of the editor whose files are in `dir` (`file://` addresses).
fn release(dir: &Path, id: &str) -> Release {
    let name = format!("VekaEditor-{id}.zip");
    let zip = dir.join(&name);
    archive(&zip);
    let sums = dir.join("SHA256SUMS.txt");
    fs::write(&sums, format!("{}  {name}\n", sha256_file(&zip).unwrap())).unwrap();
    Release {
        version: v(id),
        stable: false,
        asset_url: file_url(&zip),
        asset_size: fs::metadata(&zip).unwrap().len(),
        asset_name: name,
        sums_url: Some(file_url(&sums)),
        tag: format!("v{id}"),
        page: format!("https://example.invalid/{id}"),
    }
}

/// A Release of the veka command or of the SDK whose files are in `dir` (`file://` addresses).
fn release_of(dir: &Path, part: Part, id: &str) -> Release {
    let held = match part {
        Part::Editor => return release(dir, id),
        Part::Cli if cfg!(windows) => "bin/veka.exe",
        Part::Cli => "bin/veka",
        Part::Sdk => "include/veka.h",
    };
    let name = format!("Veka-{}-{id}.zip", part.id());
    let path = dir.join(&name);
    let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
    zip.start_file(held, zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.write_all(held.as_bytes()).unwrap();
    zip.finish().unwrap();
    let sums = dir.join(format!("SHA256SUMS-{}.txt", part.id()));
    fs::write(&sums, format!("{}  {name}\n", sha256_file(&path).unwrap())).unwrap();
    Release {
        version: v(id),
        stable: false,
        asset_url: file_url(&path),
        asset_size: fs::metadata(&path).unwrap().len(),
        asset_name: name,
        sums_url: Some(file_url(&sums)),
        tag: format!("v{id}"),
        page: format!("https://example.invalid/{id}"),
    }
}

/// A search that found the editor's Release, and nothing else.
fn found_editor(release: Release) -> Check {
    Check::Ready(vec![(Part::Editor, release)])
}

/// The field `name` of the part `part` on the Settings page.
fn of_part(hub: &Hub, part: Part, name: &str) -> Val {
    items(&field(&hub.state(), "parts"))
        .into_iter()
        .find(|p| text(&field(p, "id")) == part.id())
        .map(|p| field(&p, name))
        .unwrap()
}

fn field(v: &Val, name: &str) -> Val {
    match v {
        Val::Record(fields) => fields
            .iter()
            .find(|(k, _)| k.as_ref() == name)
            .map(|(_, v)| v.clone())
            .unwrap_or_else(|| panic!("no field {name}")),
        other => panic!("not a record: {other:?}"),
    }
}

fn items(v: &Val) -> Vec<Val> {
    match v {
        Val::Array(a) => a.to_vec(),
        other => panic!("not an array: {other:?}"),
    }
}

fn text(v: &Val) -> String {
    match v {
        Val::Str(s) => s.to_string(),
        other => panic!("not a text: {other:?}"),
    }
}

#[test]
fn a_project_opens_with_its_editor_then_the_newest() {
    let f = fixture("open");
    install(&f, "0.93.0-261220.1");
    install(&f, "0.94.0-261222.1");
    f.hub.create(&f.work, "App", "").unwrap();
    let doc = f.launches.borrow()[0].1.clone();
    assert!(doc.to_string_lossy().contains("App"));
    assert_eq!(f.launches.borrow()[0].0, editor(&f, "0.94.0-261222.1"));
    assert_eq!(
        projects::load(&f.data)[0].editor.as_deref(),
        Some("0.94.0-261222.1")
    );
    // Chosen once, kept.
    f.hub.open(&doc, "0.93.0-261220.1").unwrap();
    f.hub.open(&doc, "").unwrap();
    assert_eq!(f.launches.borrow()[2].0, editor(&f, "0.93.0-261220.1"));
    // Its version removed: the newest one.
    f.hub.remove(Part::Editor, "0.93.0-261220.1").unwrap();
    let state = f.hub.state();
    let project = &items(&field(&state, "projects"))[0];
    assert_eq!(text(&field(project, "removed")), "v0.93 (261220.1)");
    assert_eq!(text(&field(project, "version")), "v0.94 (261222.1)");
    f.hub.open(&doc, "").unwrap();
    assert_eq!(f.launches.borrow()[3].0, editor(&f, "0.94.0-261222.1"));
}

#[test]
fn without_an_editor_a_project_is_kept_and_the_reason_said() {
    let f = fixture("none");
    // Created, for the veka command or another code editor; opening it needs the editor.
    f.hub.create(&f.work, "App", "").unwrap();
    let path = projects::load(&f.data)[0].path.clone();
    let problem = f.hub.open(&path, "").unwrap_err();
    assert!(problem.contains("Install"), "{problem}");
    assert!(f.launches.borrow().is_empty());
    assert_eq!(projects::load(&f.data).len(), 1);
    // A name that cannot be a folder creates nothing.
    assert!(f.hub.create(&f.work, "a/b", "").is_err());
    assert_eq!(projects::load(&f.data).len(), 1);
}

#[test]
fn a_moved_project_is_marked_and_can_be_forgotten() {
    let f = fixture("moved");
    install(&f, "0.94.0-261222.1");
    f.hub.create(&f.work, "Gone", "").unwrap();
    let doc = f.launches.borrow()[0].1.clone();
    fs::remove_dir_all(f.work.join(if cfg!(target_os = "macos") {
        "Gone.veka"
    } else {
        "Gone"
    }))
    .unwrap();
    let state = f.hub.state();
    let project = &items(&field(&state, "projects"))[0];
    assert_eq!(field(project, "missing"), Val::Bool(true));
    assert!(f.hub.open(&doc, "").is_err());
    assert_eq!(f.launches.borrow().len(), 1);
    f.hub.forget(&doc).unwrap();
    assert!(items(&field(&f.hub.state(), "projects")).is_empty());
}

#[test]
fn only_a_veka_project_is_added() {
    let f = fixture("add");
    fs::write(f.work.join("notes.txt"), "no").unwrap();
    assert!(f.hub.add(&f.work.join("notes.txt")).is_err());
    assert!(projects::load(&f.data).is_empty());
}

#[test]
fn a_failed_download_leaves_nothing_and_can_be_retried() {
    let f = fixture("download");
    install(&f, "0.93.0-261220.1");
    let good = release(&f.work, "0.94.0-261222.1");
    let mut broken = good.clone();
    broken.asset_url = file_url(&f.work.join("not-there.zip"));
    f.hub.set_release(found_editor(broken.clone()));
    f.hub.install_now(Part::Editor, &broken);
    let state = f.hub.state();
    assert_eq!(text(&of_part(&f.hub, Part::Editor, "state")), "error");
    assert_eq!(text(&of_part(&f.hub, Part::Sdk, "state")), "idle");
    assert_eq!(items(&field(&state, "editors")).len(), 1);
    assert!(!f.data.join("Downloads").join(&broken.asset_name).exists());
    f.hub.install_now(Part::Editor, &good);
    let state = f.hub.state();
    assert_eq!(text(&of_part(&f.hub, Part::Editor, "state")), "idle");
    assert_eq!(items(&field(&state, "editors")).len(), 2);
    assert!(!f.data.join("Downloads").join(&good.asset_name).exists());
    f.hub.set_release(found_editor(good));
    assert_eq!(of_part(&f.hub, Part::Editor, "installed"), Val::Bool(true));
}

#[test]
fn a_damaged_download_is_not_installed() {
    let f = fixture("damaged");
    let bad = release(&f.work, "0.94.0-261222.1");
    fs::write(
        f.work.join("SHA256SUMS.txt"),
        format!("{}  {}\n", "0".repeat(64), bad.asset_name),
    )
    .unwrap();
    f.hub.set_release(found_editor(bad.clone()));
    f.hub.install_now(Part::Editor, &bad);
    assert!(text(&of_part(&f.hub, Part::Editor, "message")).contains("SHA-256"));
    assert!(Store::new(&f.data).list().is_empty());
}

/// A Release of Veka's setup whose files are in `dir`.
fn setup_release(dir: &Path, id: &str) -> Release {
    let name = format!("VekaSetup-{id}-x64.exe");
    let setup = dir.join(&name);
    fs::write(&setup, b"setup").unwrap();
    let sums = dir.join("SHA256SUMS.txt");
    fs::write(&sums, format!("{}  {name}\n", sha256_file(&setup).unwrap())).unwrap();
    Release {
        version: v(id),
        stable: false,
        asset_url: file_url(&setup),
        asset_size: 5,
        asset_name: name,
        sums_url: Some(file_url(&sums)),
        tag: format!("v{id}"),
        page: format!("https://example.invalid/{id}"),
    }
}

fn state_of(hub: &Hub, part: &str) -> String {
    text(&field(&field(&hub.state(), part), "state"))
}

#[test]
fn a_newer_veka_is_downloaded_checked_and_put_in_place() {
    let f = fixture("veka-update");
    let applied: Arc<Mutex<Vec<Vec<u8>>>> = Arc::default();
    let seen = applied.clone();
    let hub = f
        .hub
        .clone()
        .with_applier(Arc::new(move |setup: &Path, _: &Path| {
            seen.lock().unwrap().push(fs::read(setup).unwrap());
            Ok(())
        }));
    assert_eq!(state_of(&hub, "update"), "none");
    let release = setup_release(&f.work, "0.96.0-261223.1");
    hub.set_update(Some(release.clone()));
    assert_eq!(state_of(&hub, "update"), "available");
    let update = field(&hub.state(), "update");
    assert_eq!(text(&field(&update, "version")), "v0.96 (261223.1)");
    // A damaged file is never run.
    fs::write(
        f.work.join("SHA256SUMS.txt"),
        format!("{}  {}\n", "0".repeat(64), release.asset_name),
    )
    .unwrap();
    hub.update_now(&release);
    assert_eq!(state_of(&hub, "update"), "error");
    assert!(applied.lock().unwrap().is_empty());
    // Retried with the right file.
    let release = setup_release(&f.work, "0.96.0-261223.1");
    hub.update_now(&release);
    assert_eq!(applied.lock().unwrap().as_slice(), [b"setup".to_vec()]);
}

#[test]
fn nothing_is_downloaded_by_itself() {
    let f = fixture("first");
    let releases: Vec<(Part, Release)> = Part::ALL
        .into_iter()
        .map(|part| (part, release_of(&f.work, part, "0.108.0-261223.1")))
        .collect();
    f.hub.found(Check::Ready(releases), None);
    std::thread::sleep(Duration::from_millis(100));
    for part in Part::ALL {
        assert_eq!(text(&of_part(&f.hub, part, "state")), "idle");
        assert!(Store::of(&f.data, part).list().is_empty());
    }
}

#[test]
fn the_command_and_the_sdk_install_without_the_editor() {
    let f = fixture("parts");
    let cli = release_of(&f.work, Part::Cli, "0.108.0-261223.1");
    let sdk = release_of(&f.work, Part::Sdk, "0.108.0-261223.1");
    f.hub.set_release(Check::Ready(vec![
        (Part::Cli, cli.clone()),
        (Part::Sdk, sdk.clone()),
    ]));
    assert_eq!(of_part(&f.hub, Part::Sdk, "available"), Val::Bool(true));
    assert_eq!(of_part(&f.hub, Part::Sdk, "has"), Val::Bool(false));
    // This Release has no editor: it isn't offered.
    assert_eq!(of_part(&f.hub, Part::Editor, "available"), Val::Bool(false));
    f.hub.install_now(Part::Cli, &cli);
    f.hub.install_now(Part::Sdk, &sdk);
    assert_eq!(of_part(&f.hub, Part::Cli, "installed"), Val::Bool(true));
    assert_eq!(of_part(&f.hub, Part::Sdk, "installed"), Val::Bool(true));
    assert!(Store::new(&f.data).list().is_empty());
    let installed = items(&field(&f.hub.state(), "installed"));
    let parts: Vec<String> = installed.iter().map(|i| text(&field(i, "part"))).collect();
    assert_eq!(parts, ["cli", "sdk"]);
    // An editor to open projects with is still missing.
    assert!(items(&field(&f.hub.state(), "editors")).is_empty());
    let removed = f
        .hub
        .call("hubRemove", &[Val::from("sdk"), Val::from("0.108.0-261223.1")]);
    assert_eq!(text(&removed.unwrap().unwrap()), "");
    assert!(Store::of(&f.data, Part::Sdk).list().is_empty());
    assert_eq!(Store::of(&f.data, Part::Cli).list().len(), 1);
}

#[test]
fn an_older_installed_part_is_offered_an_update() {
    let f = fixture("older");
    let old = release_of(&f.work, Part::Sdk, "0.108.0-261223.1");
    f.hub.set_release(Check::Ready(vec![(Part::Sdk, old.clone())]));
    f.hub.install_now(Part::Sdk, &old);
    let new = release_of(&f.work, Part::Sdk, "0.109.0-261224.1");
    f.hub.set_release(Check::Ready(vec![(Part::Sdk, new)]));
    assert_eq!(of_part(&f.hub, Part::Sdk, "installed"), Val::Bool(false));
    assert_eq!(of_part(&f.hub, Part::Sdk, "has"), Val::Bool(true));
    let shown = texts(&f, "settings");
    assert!(shown.iter().any(|t| t == "Update"), "{shown:?}");
}

#[test]
fn the_sdk_of_an_older_editor_is_taken_over() {
    let f = fixture("takeover");
    let zip = f.work.join("old.zip");
    let exe = editor_exe(Path::new("")).to_string_lossy().replace('\\', "/");
    let sdk = if cfg!(target_os = "macos") {
        "VekaEditor.app/Contents/Resources/sdk/include/veka.h"
    } else {
        "sdk/include/veka.h"
    };
    let mut archive = zip::ZipWriter::new(fs::File::create(&zip).unwrap());
    for file in [exe.as_str(), sdk] {
        archive
            .start_file(file, zip::write::SimpleFileOptions::default())
            .unwrap();
        archive.write_all(b"old").unwrap();
    }
    archive.finish().unwrap();
    Store::new(&f.data)
        .install(&zip, v("0.106.0-261223.10"), None)
        .unwrap();
    f.hub.take_over().join().unwrap();
    assert_eq!(Store::of(&f.data, Part::Sdk).list()[0].id(), "0.106.0-261223.10");
    assert!(f.data.join("SDK/current/include/veka.h").is_file());
}

#[test]
fn rust_takes_a_line_for_cargo_on_the_release() {
    let f = fixture("rust");
    let sdk = release_of(&f.work, Part::Sdk, "0.108.0-261223.1");
    f.hub.set_release(Check::Ready(vec![(Part::Sdk, sdk)]));
    let line = text(&field(&f.hub.state(), "rust"));
    assert_eq!(
        line,
        r#"veka = { git = "https://github.com/TheMiniBoss/Veka", tag = "v0.108.0-261223.1" }"#
    );

    // Install writes that line in the app picked, as the page asks for it.
    let app = f.work.join("radio");
    fs::create_dir_all(&app).unwrap();
    fs::write(app.join("Cargo.toml"), "[package]\nname = \"radio\"\n").unwrap();
    let source = format!(
        "view App {{ Text(hubAddRust({:?}).name) }}",
        app.to_string_lossy()
    );
    let program = Program::new(&source);
    program.set_system(Rc::new(Host(f.hub.clone())));
    let mut page = Surface::new(program.view("App"));
    page.frame();
    assert_eq!(Program::take_runtime_error(), None);
    assert!(page.texts().iter().any(|t| t == "radio"), "{:?}", page.texts());
    let written = fs::read_to_string(app.join("Cargo.toml")).unwrap();
    assert!(
        written.ends_with(&format!("[dependencies]\n{line}\n")),
        "{written}"
    );
    assert!(f.hub.add_to_rust(&f.work).is_err());
}

#[test]
fn a_newer_veka_is_offered() {
    let f = fixture("notice");
    install(&f, "0.96.0-261223.1");
    assert!(!texts(&f, "projects").iter().any(|t| t == "Update"));
    f.hub.set_update(Some(setup_release(&f.work, "0.97.0-261224.1")));
    // On every page, and in full in the settings.
    assert!(texts(&f, "projects").iter().any(|t| t == "Update"));
    let shown = texts(&f, "settings");
    assert!(
        shown.iter().any(|t| t == "Veka v0.97 (261224.1) is available"),
        "{shown:?}"
    );
    assert!(shown.iter().any(|t| t == "Update and restart"), "{shown:?}");
}

/// The hub's functions, then the files' (as in the app).
struct Host(Hub);

impl System for Host {
    fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
        self.0
            .call(name, args)
            .or_else(|| veka_system::FsSystem::new().call(name, args))
    }

    fn view_in(
        &self,
        name: &str,
        args: &[(Option<String>, Val)],
        children: Vec<veka::ui::Element>,
        source_dir: Option<&Path>,
    ) -> Option<Result<veka::ui::Element, String>> {
        self.0.view_in(name, args, children, source_dir)
    }
}

/// The texts of the hub's window, on the page of `page`.
fn texts(f: &Fixture, page: &str) -> Vec<String> {
    texts_in(f, page, "en-US")
}

fn texts_in(f: &Fixture, page: &str, locale: &str) -> Vec<String> {
    texts_of(f, page, "", locale)
}

/// [`texts_in`] with the package a link asks to show.
fn texts_of(f: &Fixture, page: &str, package: &str, locale: &str) -> Vec<String> {
    let name = if package.is_empty() {
        page.to_string()
    } else {
        format!("{page}-{}", package.replace('/', "-"))
    };
    texts_as(f, page, package, &name, locale)
}

/// [`texts_in`], written as `name` when the pages are dumped.
fn texts_named(f: &Fixture, page: &str, name: &str, locale: &str) -> Vec<String> {
    texts_as(f, page, "", name, locale)
}

fn texts_as(f: &Fixture, page: &str, package: &str, name: &str, locale: &str) -> Vec<String> {
    clear_string_catalogs();
    add_string_catalog(StringCatalog::parse(STRINGS).unwrap());
    // As on a system in that language (the test thread's own).
    set_system_locale(Locale::new(locale));
    let program = Program::new(HUB_VK);
    let errors: Vec<String> = program.errors().iter().map(ToString::to_string).collect();
    assert!(errors.is_empty(), "{errors:?}");
    program.set_system(Rc::new(Host(f.hub.clone())));
    program.set_model(veka_hub::model(page, "", package));
    let mut s = Surface::new(program.view(HUB_VIEW));
    s.resize(Size::new(1040.0, 680.0), 1.0);
    s.frame();
    s.frame();
    assert!(program.errors().is_empty());
    assert_eq!(Program::take_runtime_error(), None);
    snapshot(&mut s, &format!("{name}-{locale}"));
    // Every page follows the Guidelines (an icon-only button has a name…).
    let warnings = s.design_check(&[]);
    assert!(warnings.is_empty(), "{page}: {warnings:?}");
    s.texts()
}

/// With `VEKA_DUMP_DIR` set, writes the window there as `page.png`, to check it by eye.
fn snapshot(s: &mut Surface, name: &str) {
    if std::env::var_os("VEKA_DUMP_DIR").is_none() {
        return;
    }
    s.resize(Size::new(1040.0, 680.0), 2.0);
    s.frame();
    dump(s, name, 2.0);
}

/// The same, of the last frame as it is.
fn dump(s: &Surface, name: &str, scale: f32) {
    let Some(dir) = std::env::var_os("VEKA_DUMP_DIR") else {
        return;
    };
    let (width, height) = ((1040.0 * scale) as u32, (680.0 * scale) as u32);
    let gpu = veka_render_wgpu::Gpu::headless().unwrap();
    let frame = veka_render_wgpu::FrameInfo { width, height, scale };
    let bytes = veka_render_wgpu::render_to_rgba(&gpu, s.draw_list(), frame);
    let file = fs::File::create(Path::new(&dir).join(format!("{name}.png"))).unwrap();
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().unwrap().write_image_data(&bytes).unwrap();
}

#[test]
fn the_pages_show_projects_and_versions() {
    let f = fixture("pages");
    // The first launch: one button, once the editor to download is known.
    f.hub
        .set_release(found_editor(release(&f.work, "0.94.0-261222.1")));
    let first = texts_named(&f, "projects", "welcome", "en-US");
    for expected in [
        "Welcome to Veka",
        "Install Veka Editor",
        "Continue without the editor",
    ] {
        assert!(first.iter().any(|t| t == expected), "{expected}: {first:?}");
    }
    assert!(!first.iter().any(|t| t == "Open…"), "{first:?}");
    install(&f, "0.93.0-261220.1");
    let empty = texts_named(&f, "projects", "projects-none", "en-US");
    assert!(empty.iter().any(|t| t == "No projects yet"), "{empty:?}");
    f.hub.create(&f.work, "Meteo", "").unwrap();
    // Its editor starts: the card says so.
    let shown = texts(&f, "projects");
    assert!(shown.iter().any(|t| t == "Meteo"), "{shown:?}");
    assert!(shown.iter().any(|t| t == "Opening…"), "{shown:?}");
    f.hub.set_release(Check::Ready(
        Part::ALL
            .into_iter()
            .map(|part| (part, release_of(&f.work, part, "0.94.0-261222.1")))
            .collect(),
    ));
    let installs = texts(&f, "settings");
    for expected in [
        "Veka Editor v0.93 (261220.1)",
        "For developers",
        "Veka command",
        "C and C++ SDK",
        "Rust",
        "Update",
        "Install…",
    ] {
        assert!(installs.iter().any(|t| t == expected), "{expected}: {installs:?}");
    }
}

#[test]
fn the_pages_are_in_french_on_a_french_system() {
    let f = fixture("french");
    install(&f, "0.93.0-261220.1");
    f.hub.create(&f.work, "Meteo", "").unwrap();
    let projects = texts_in(&f, "projects", "fr-FR");
    for expected in [
        "Projets",
        "Bibliothèque",
        "Apprendre",
        "Réglages",
        "Nouveau projet",
        "Ouvrir…",
        "Ouverture…",
        "Plus",
    ] {
        assert!(projects.iter().any(|t| t == expected), "{expected}: {projects:?}");
    }
    f.hub
        .set_release(found_editor(release(&f.work, "0.94.0-261222.1")));
    let installs = texts_in(&f, "settings", "fr-FR");
    for expected in [
        "Réglages",
        // An editor is installed, older than the latest one.
        "Mettre à jour",
        "Pour les développeurs",
        "Versions installées",
        "Commande veka",
        "SDK C et C++",
        "Installer…",
    ] {
        assert!(installs.iter().any(|t| t == expected), "{expected}: {installs:?}");
    }
}

#[test]
fn every_symbol_named_in_the_pages_exists() {
    for source in [HUB_VK, include_str!("../../veka-icon/src/page.rs")] {
        let named = source.split("SystemImage(\"").skip(1).chain(
            source
                .split("ContentUnavailableView::new(\"No project\", \"")
                .skip(1),
        );
        for name in named.map(|rest| rest.split('"').next().unwrap()) {
            let glyph = veka::symbols::glyph(name, Default::default());
            assert!(glyph.is_some(), "no symbol named {name}");
        }
    }
}

/// The framework's own text ("no results") follows the language of Veka, without entries of its own.
#[test]
fn a_search_with_no_project_speaks_french() {
    use veka::ui::{InputEvent, PointerButton};
    let f = fixture("search");
    install(&f, "0.93.0-261220.1");
    // The search comes with more projects than a glance takes in.
    for n in 1..=7 {
        f.hub.create(&f.work, &format!("Meteo {n}"), "").unwrap();
    }
    clear_string_catalogs();
    add_string_catalog(StringCatalog::parse(STRINGS).unwrap());
    set_system_locale(Locale::new("fr-FR"));
    let program = Program::new(HUB_VK);
    program.set_system(Rc::new(Host(f.hub.clone())));
    program.set_model(veka_hub::model("projects", "", ""));
    let mut s = Surface::new(program.view(HUB_VIEW));
    s.resize(Size::new(1040.0, 680.0), 1.0);
    s.frame();
    s.frame();
    // The field's placeholder is not one of the window's texts.
    let position = s
        .rects_of("TextField")
        .first()
        .expect("the search field")
        .center();
    s.handle(InputEvent::PointerMoved { position });
    for event in [
        InputEvent::PointerDown {
            position,
            button: PointerButton::Primary,
        },
        InputEvent::PointerUp {
            position,
            button: PointerButton::Primary,
        },
    ] {
        s.handle(event);
    }
    for c in "zzz".chars() {
        s.handle(InputEvent::Char(c));
        s.frame();
    }
    s.frame();
    snapshot(&mut s, "projects-search-fr-FR");
    let texts = s.texts();
    for expected in [
        "Aucun résultat pour « zzz »",
        "Vérifier l’orthographe ou essayer une autre recherche.",
    ] {
        assert!(texts.iter().any(|t| t == expected), "{expected} in {texts:?}");
    }
}

/// A hub whose Library reads a catalogue of an add-on and a plugin.
fn with_catalogue(f: &Fixture) -> Hub {
    let catalogue = f.work.join("library.json");
    let download = |name: &str| {
        serde_json::json!([{ "version": "1.0.0", "sha256": "a".repeat(64),
            "url": format!("https://github.com/ada/{name}/releases/download/v1/{name}.zip") }])
    };
    let package = |id: &str, kind: &str, name: &str, description: &str| {
        let category = if kind == "addon" { "effects" } else { "3d" };
        serde_json::json!({ "id": id, "category": category, "kind": kind, "name": name, "description": description,
            "author": "Ada", "license": "MIT", "versions": download(name) })
    };
    fs::write(
        &catalogue,
        serde_json::json!({ "packages": [
            package("ada/sparks", "addon", "Sparks", "Little sparks for your buttons."),
            package("ada/shader", "plugin", "Shader", "Effects drawn by the graphics card."),
            { "id": "veka/lyoka", "kind": "plugin", "name": "Lyoka", "description": "3D scene views.",
              "author": "Veka", "license": "", "bundled": true, "versions": [{ "version": "0.2.2" }] },
        ] })
        .to_string(),
    )
    .unwrap();
    let library = Library::new(
        Some(f.work.join("library")),
        f.data.join("Downloads"),
        Arc::new(|| {}),
    )
    .with_fetcher(Arc::new(move |url: &str, dest: &Path| {
        if url != veka_hub::INDEX_URL {
            return Err("not reachable".into());
        }
        fs::copy(&catalogue, dest).map(|_| ()).map_err(|e| e.to_string())
    }));
    library.refresh_now();
    f.hub.clone().with_library(library)
}

#[test]
fn the_library_page_lists_packages_and_shows_one() {
    let mut f = fixture("library-page");
    f.hub = with_catalogue(&f);
    let list = texts(&f, "library");
    for expected in [
        "Library",
        "Tools",
        "Icon Creator",
        "Symbols",
        "Add-ons and plugins",
        "Sparks",
        "Shader",
        "Install",
        "Add to project…",
    ] {
        assert!(list.iter().any(|t| t == expected), "{expected}: {list:?}");
    }
    let detail = texts_of(&f, "library", "ada/sparks", "en-US");
    for expected in [
        "Sparks",
        "Add-on",
        "Add to project…",
        "Category: Effects and animation",
        "Identifier: ada/sparks",
        "Author: Ada",
    ] {
        assert!(detail.iter().any(|t| t == expected), "{expected}: {detail:?}");
    }
    let unknown = texts_of(&f, "library", "ada/nothing", "en-US");
    assert!(
        unknown.iter().any(|t| t == "This package isn't in the Library."),
        "{unknown:?}"
    );
    // A link followed offline says so, instead of saying the package doesn't exist.
    let mut offline = fixture("library-offline");
    offline.hub = {
        let library = Library::new(None, offline.data.join("Downloads"), Arc::new(|| {}))
            .with_fetcher(Arc::new(|_: &str, _: &Path| Err("not reachable".into())));
        library.refresh_now();
        offline.hub.clone().with_library(library)
    };
    let unreached = texts_of(&offline, "library", "ada/offline", "en-US");
    assert!(
        unreached
            .iter()
            .any(|t| t.starts_with("Couldn't reach the Library")),
        "{unreached:?}"
    );
    let french = texts_in(&f, "library", "fr-FR");
    for expected in [
        "Bibliothèque",
        "Outils",
        "Modules et plugins",
        "Ajouter au projet…",
    ] {
        assert!(french.iter().any(|t| t == expected), "{expected}: {french:?}");
    }
    let french = texts_of(&f, "library", "ada/shader", "fr-FR");
    assert!(french.iter().any(|t| t == "Installer"), "{french:?}");
    // A plugin that comes with Veka says so and offers no Install, in the list and on its page.
    assert!(list.iter().any(|t| t == "Comes with Veka"), "{list:?}");
    let lyoka = texts_of(&f, "library", "veka/lyoka", "fr-FR");
    for expected in ["Lyoka", "Inclus avec Veka", "Identifiant : veka/lyoka"] {
        assert!(
            lyoka.iter().any(|t| t.replace('\u{a0}', " ") == expected),
            "{expected}: {lyoka:?}"
        );
    }
    // The question asked before installing a plugin holds one, hidden.
    let installs = |texts: &[String]| texts.iter().filter(|t| *t == "Installer").count();
    assert_eq!((installs(&french), installs(&lyoka)), (2, 1), "{lyoka:?}");
}

/// The hub's system with the files and links the app receives while it runs, as macOS sends them.
struct Running(Hub, veka_system::LaunchFiles);

impl System for Running {
    fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
        self.0.call(name, args).or_else(|| {
            veka_system::FsSystem::new()
                .with_launch_files(self.1.clone())
                .call(name, args)
        })
    }
}

#[test]
fn a_link_received_while_veka_runs_shows_its_package_and_installs_nothing() {
    let mut f = fixture("link");
    f.hub = with_catalogue(&f);
    clear_string_catalogs();
    add_string_catalog(StringCatalog::parse(STRINGS).unwrap());
    set_system_locale(Locale::new("en-US"));
    let launched: veka_system::LaunchFiles = Default::default();
    let program = Program::new(HUB_VK);
    program.set_system(Rc::new(Running(f.hub.clone(), launched.clone())));
    program.set_model(veka_hub::model("projects", "", ""));
    let mut s = Surface::new(program.view(HUB_VIEW));
    s.resize(Size::new(1040.0, 680.0), 1.0);
    s.frame();
    launched.borrow_mut().push("veka://library/ada/sparks".into());
    program.set_model(program.model());
    s.frame();
    s.frame();
    assert_eq!(Program::take_runtime_error(), None);
    let texts = s.texts();
    assert!(texts.iter().any(|t| t == "Identifier: ada/sparks"), "{texts:?}");
    assert!(!f.work.join("library").join("Addons").exists());
}

#[test]
fn the_learn_page_shows_the_documentation_and_a_project_wiki() {
    let f = fixture("learn");
    install(&f, "0.93.0-261220.1");
    f.hub.create(&f.work, "Meteo", "").unwrap();
    let learn = texts(&f, "learn");
    for expected in ["Get Started", "Guides", "Veka Guidelines", "Views"] {
        assert!(learn.iter().any(|t| t == expected), "{expected}: {learn:?}");
    }
    // Without a project's wiki asked for, the sidebar has none (the welcome page still names it).
    assert!(!learn.iter().any(|t| t == "Start a wiki"), "{learn:?}");

    assert!(f.hub.wiki(&f.work.join("nothing.veka")).is_err());

    // From a project's menu to its wiki, then back to Learn by the sidebar.
    clear_string_catalogs();
    add_string_catalog(StringCatalog::parse(STRINGS).unwrap());
    set_system_locale(Locale::new("en-US"));
    let program = Program::new(HUB_VK);
    program.set_system(Rc::new(Host(f.hub.clone())));
    program.set_model(veka_hub::model("projects", "", ""));
    let mut s = Surface::new(program.view(HUB_VIEW));
    s.resize(Size::new(1040.0, 680.0), 1.0);
    s.frame();
    click_text(&mut s, "More");
    click_text(&mut s, "Project Wiki");
    let wiki = s.texts();
    assert!(wiki.iter().any(|t| t == "Start a wiki"), "{wiki:?}");
    click_text(&mut s, "Projects");
    click_text(&mut s, "Learn");
    let learn = s.texts();
    assert!(learn.iter().any(|t| t == "Get Started"), "{learn:?}");
    assert!(!learn.iter().any(|t| t == "Start a wiki"), "{learn:?}");
    assert_eq!(Program::take_runtime_error(), None);

    // A French system: Veka's words and the documentation's (its pages stay in English).
    let french = texts_in(&fixture("learn-french"), "learn", "fr-FR");
    for expected in ["Apprendre", "Commencer", "Bienvenue"] {
        assert!(french.iter().any(|t| t == expected), "{expected}: {french:?}");
    }

    // The wiki of a project in French: its titles too.
    let f = fixture("learn-wiki-french");
    install(&f, "0.93.0-261220.1");
    f.hub.create(&f.work, "Meteo", "").unwrap();
    clear_string_catalogs();
    add_string_catalog(StringCatalog::parse(STRINGS).unwrap());
    set_system_locale(Locale::new("fr-FR"));
    let program = Program::new(HUB_VK);
    program.set_system(Rc::new(Host(f.hub.clone())));
    program.set_model(veka_hub::model("projects", "", ""));
    let mut s = Surface::new(program.view(HUB_VIEW));
    s.resize(Size::new(1040.0, 680.0), 1.0);
    s.frame();
    click_text(&mut s, "Plus");
    click_text(&mut s, "Wiki du projet");
    snapshot(&mut s, "learn-wiki-fr-FR");
    let wiki = s.texts();
    assert!(wiki.iter().any(|t| t == "Commencer un wiki"), "{wiki:?}");
    for english in ["Start a wiki", "Project Wiki"] {
        assert!(!wiki.iter().any(|t| t == english), "{english}: {wiki:?}");
    }
    assert_eq!(Program::take_runtime_error(), None);
}

#[test]
fn the_tools_page_opens_symbols_and_comes_back() {
    let f = fixture("tools");
    let tools = texts(&f, "library");
    for expected in ["Tools", "Symbols", "Icon Creator"] {
        assert!(tools.iter().any(|t| t == expected), "{expected}: {tools:?}");
    }

    clear_string_catalogs();
    add_string_catalog(StringCatalog::parse(STRINGS).unwrap());
    set_system_locale(Locale::new("fr-FR"));
    let program = Program::new(HUB_VK);
    program.set_system(Rc::new(Host(f.hub.clone())));
    program.set_model(veka_hub::model("library", "", ""));
    let mut s = Surface::new(program.view(HUB_VIEW));
    s.resize(Size::new(1040.0, 680.0), 1.0);
    s.frame();
    click_text(&mut s, "Symboles");
    snapshot(&mut s, "tools-symbols-fr-FR");
    let symbols = s.texts();
    // The page Veka Editor shows, in French, over the whole window.
    for expected in ["Copier le code", "Mes symboles", "Bibliothèque"] {
        assert!(symbols.iter().any(|t| t == expected), "{expected}: {symbols:?}");
    }
    assert!(!symbols.iter().any(|t| t == "Apprendre"), "{symbols:?}");
    click_text(&mut s, "Bibliothèque");
    let back = s.texts();
    assert!(back.iter().any(|t| t == "Apprendre"), "{back:?}");
    assert!(!back.iter().any(|t| t == "Mes symboles"), "{back:?}");
    assert_eq!(Program::take_runtime_error(), None);
}

#[test]
fn the_tools_page_opens_icon_creator_on_a_recent_project() {
    let f = fixture("icons");
    install(&f, "0.93.0-261220.1");
    f.hub.create(&f.work, "Meteo", "").unwrap();
    clear_string_catalogs();
    add_string_catalog(StringCatalog::parse(STRINGS).unwrap());
    set_system_locale(Locale::new("fr-FR"));
    let program = Program::new(HUB_VK);
    program.set_system(Rc::new(Host(f.hub.clone())));
    program.set_model(veka_hub::model("library", "", ""));
    let mut s = Surface::new(program.view(HUB_VIEW));
    s.resize(Size::new(1040.0, 680.0), 1.0);
    s.frame();
    click_text(&mut s, "Icon Creator");
    let shown = s.texts();
    for expected in ["Bibliothèque", "Aucun projet", "Meteo"] {
        assert!(shown.iter().any(|t| t == expected), "{expected}: {shown:?}");
    }
    click_text(&mut s, "Meteo");
    snapshot(&mut s, "tools-icons-fr-FR");
    let opened = s.texts();
    for expected in ["Fond", "Utiliser cette icône"] {
        assert!(opened.iter().any(|t| t == expected), "{expected}: {opened:?}");
    }
    click_text(&mut s, "Bibliothèque");
    assert!(s.texts().iter().any(|t| t == "Apprendre"));
    assert_eq!(Program::take_runtime_error(), None);
}

/// A tool's card is a button of its own: it opens the tool when pressed anywhere, and swells under the
/// press.
#[test]
fn a_tool_card_swells_under_a_press_and_opens_the_tool() {
    use veka::foundation::Instant;
    use veka::graphics::{BackdropEffect, DrawCommand};
    use veka::ui::{InputEvent, PointerButton};
    let f = fixture("cards");
    clear_string_catalogs();
    add_string_catalog(StringCatalog::parse(STRINGS).unwrap());
    set_system_locale(Locale::new("en-US"));
    let program = Program::new(HUB_VK);
    program.set_system(Rc::new(Host(f.hub.clone())));
    program.set_model(veka_hub::model("library", "", ""));
    let mut s = Surface::new(program.view(HUB_VIEW));
    s.resize(Size::new(1040.0, 680.0), 1.0);
    let mut clock = 0.0_f64;
    let mut frames = |s: &mut Surface, n: usize| {
        for _ in 0..n {
            clock += 1.0 / 60.0;
            s.frame_at(Instant::from_nanos((clock * 1e9) as u64));
        }
    };
    frames(&mut s, 30);
    // The card holding the Symbols tool: the surface around its description.
    let description = s
        .texts()
        .iter()
        .position(|t| t.starts_with("Pick a symbol"))
        .expect("the Symbols card");
    let inside = s.rects_of("Text")[description].center();
    let card = |s: &Surface| {
        s.draw_list()
            .commands
            .iter()
            .filter_map(|c| match c {
                DrawCommand::Backdrop {
                    rect,
                    effect: BackdropEffect::Material(_),
                    ..
                } if rect.contains(inside) => Some(*rect),
                _ => None,
            })
            .min_by(|a, b| (a.width() * a.height()).total_cmp(&(b.width() * b.height())))
            .expect("a card of matter")
    };
    let at_rest = card(&s);
    s.handle(InputEvent::PointerMoved { position: inside });
    s.handle(InputEvent::PointerDown {
        position: inside,
        button: PointerButton::Primary,
    });
    frames(&mut s, 30);
    let held = card(&s);
    assert!(held.height() > at_rest.height() + 2.0, "{at_rest:?} {held:?}");
    s.handle(InputEvent::PointerUp {
        position: inside,
        button: PointerButton::Primary,
    });
    frames(&mut s, 60);
    let opened = s.texts();
    assert!(opened.iter().any(|t| t == "Copy code"), "{opened:?}");
    assert_eq!(Program::take_runtime_error(), None);
}

/// Lets the animations end.
fn settle(s: &mut Surface) {
    for i in 0..90u64 {
        let now = veka::foundation::Instant::from_nanos(10_000_000_000 + i * 16_000_000);
        s.frame_at(now);
    }
}

/// Clicks the first text `text` of the window, and lets it settle.
fn click_text(s: &mut Surface, text: &str) {
    click_nth_text(s, text, 0);
}

fn click_nth_text(s: &mut Surface, text: &str, n: usize) {
    let texts = s.texts();
    let i = texts
        .iter()
        .enumerate()
        .filter(|(_, t)| *t == text)
        .nth(n)
        .map(|(i, _)| i)
        .unwrap_or_else(|| panic!("{text} {n} in {texts:?}"));
    let position = s.rects_of("Text")[i].center();
    click_at(s, position);
}

fn click_at(s: &mut Surface, position: veka::prelude::Point) {
    use veka::ui::{InputEvent, PointerButton};
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerMoved { position });
    s.handle(InputEvent::PointerDown { position, button });
    s.handle(InputEvent::PointerUp { position, button });
    s.frame();
    s.frame();
}

/// The documentation in the Learn page doesn't add a second sidebar button next to Veka's.
#[test]
fn the_learn_page_has_back_and_forward_only() {
    let f = fixture("learn-toolbar");
    install(&f, "0.93.0-261220.1");
    clear_string_catalogs();
    add_string_catalog(StringCatalog::parse(STRINGS).unwrap());
    set_system_locale(Locale::new("en-US"));
    let program = Program::new(HUB_VK);
    program.set_system(Rc::new(Host(f.hub.clone())));
    program.set_model(veka_hub::model("learn", "", ""));
    let mut s = Surface::new(program.view(HUB_VIEW));
    s.resize(Size::new(1040.0, 680.0), 1.0);
    s.frame();
    s.frame();
    let icons: Vec<_> = s
        .rects_of("SystemImage")
        .into_iter()
        .filter(|r| r.origin.y < 90.0 && r.origin.x < 200.0 && r.width() > 0.0)
        .collect();
    // Back and Forward: the hub has no sidebar of its own to hide.
    assert_eq!(icons.len(), 2, "{icons:?}");
}

/// Editing a wiki page at Veka's smallest window: the editor and its preview both fit.
#[test]
fn a_wiki_page_being_written_fits_the_smallest_window() {
    use veka::ui::InputEvent;
    let f = fixture("learn-narrow");
    install(&f, "0.93.0-261220.1");
    f.hub.create(&f.work, "Meteo", "").unwrap();
    // A project is a package on macOS.
    let project = if cfg!(target_os = "macos") {
        "Meteo.veka"
    } else {
        "Meteo"
    };
    let wiki = f.work.join(project).join("Wiki");
    fs::create_dir_all(&wiki).unwrap();
    fs::write(
        wiki.join("Notes.md"),
        "# Notes\n\nA paragraph long enough to fill the whole width of the preview, and then some more of it.\n",
    )
    .unwrap();
    clear_string_catalogs();
    add_string_catalog(StringCatalog::parse(STRINGS).unwrap());
    set_system_locale(Locale::new("en-US"));
    let program = Program::new(HUB_VK);
    program.set_system(Rc::new(Host(f.hub.clone())));
    program.set_model(veka_hub::model("projects", "", ""));
    let mut s = Surface::new(program.view(HUB_VIEW));
    s.resize(Size::new(veka_hub::MIN_SIZE.0, veka_hub::MIN_SIZE.1), 1.0);
    s.frame();
    click_text(&mut s, "More");
    click_text(&mut s, "Project Wiki");
    click_text(&mut s, "Notes");
    // The toolbar's button shows its icon only: found as screen readers name it.
    let edit = s
        .accessibility_update()
        .nodes
        .iter()
        .find(|(_, n)| n.label() == Some("Edit"))
        .and_then(|(_, n)| n.bounds())
        .expect("the Edit button");
    let edit = veka::ui::Point::new(
        ((edit.x0 + edit.x1) / 2.0) as f32,
        ((edit.y0 + edit.y1) / 2.0) as f32,
    );
    let button = veka::ui::PointerButton::Primary;
    s.handle(InputEvent::PointerDown {
        position: edit,
        button,
    });
    s.handle(InputEvent::PointerUp {
        position: edit,
        button,
    });
    s.frame();
    s.frame();
    assert_eq!(Program::take_runtime_error(), None);
    let preview = s
        .texts()
        .iter()
        .zip(s.rects_of("Text"))
        .filter(|(t, _)| t.starts_with("A paragraph long enough"))
        .map(|(_, r)| r)
        .find(|r| r.width() > 0.0)
        .expect("the preview's paragraph");
    assert!(
        preview.max_x() <= veka_hub::MIN_SIZE.0,
        "{preview:?} past {}",
        veka_hub::MIN_SIZE.0
    );
}

/// The list can change while a row's menu is open (an install ends, a version is removed): the menu must
/// never move to another version.
#[test]
fn an_open_menu_never_moves_to_another_installed_version() {
    let f = fixture("menu-row");
    install(&f, "0.93.0-261220.1");
    install(&f, "0.94.0-261221.1");
    clear_string_catalogs();
    add_string_catalog(StringCatalog::parse(STRINGS).unwrap());
    set_system_locale(Locale::new("en-US"));
    let program = Program::new(HUB_VK);
    program.set_system(Rc::new(Host(f.hub.clone())));
    program.set_model(veka_hub::model("settings", "", ""));
    let mut s = Surface::new(program.view(HUB_VIEW));
    s.resize(Size::new(1040.0, 680.0), 1.0);
    s.frame();
    let open = |s: &Surface| s.rects_of("Menu").iter().filter(|r| r.width() > 0.0).count();
    // Choosing Remove… closes the menu before the alert.
    click_text(&mut s, "Installed versions");
    settle(&mut s);
    click_text(&mut s, "More");
    assert_eq!(open(&s), 1);
    click_text(&mut s, "Remove…");
    assert_eq!(open(&s), 0, "closed by its destructive line");
    click_text(&mut s, "Cancel");
    click_text(&mut s, "More");
    assert_eq!(open(&s), 1);
    f.hub.remove(Part::Editor, "0.94.0-261221.1").unwrap();
    s.refresh();
    s.frame();
    s.frame();
    assert_eq!(open(&s), 0, "the menu of the removed version is gone");
}

#[test]
fn an_open_menu_never_moves_to_another_project() {
    let f = fixture("menu-project");
    install(&f, "0.93.0-261220.1");
    f.hub.create(&f.work, "Meteo", "").unwrap();
    f.hub.create(&f.work, "Radio", "").unwrap();
    clear_string_catalogs();
    add_string_catalog(StringCatalog::parse(STRINGS).unwrap());
    set_system_locale(Locale::new("en-US"));
    let program = Program::new(HUB_VK);
    program.set_system(Rc::new(Host(f.hub.clone())));
    program.set_model(veka_hub::model("projects", "", ""));
    let mut s = Surface::new(program.view(HUB_VIEW));
    s.resize(Size::new(1040.0, 680.0), 1.0);
    s.frame();
    let open = |s: &Surface| s.rects_of("Menu").iter().filter(|r| r.width() > 0.0).count();
    click_text(&mut s, "More");
    assert_eq!(open(&s), 1);
    // The newest project, Radio, is the first row: it goes.
    let project = if cfg!(target_os = "macos") {
        "Radio.veka"
    } else {
        "Radio/Radio.veka"
    };
    f.hub.forget(&f.work.join(project)).unwrap();
    assert!(!format!("{:?}", f.hub.state()).contains("Radio"));
    s.refresh();
    s.frame();
    s.frame();
    assert_eq!(open(&s), 0, "the menu of the forgotten project is gone");
}

/// The hub asks for the page again after removing a project: nothing else on the page changes.
#[test]
fn a_project_removed_from_the_list_leaves_the_page_at_once() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let f = fixture("forget-row");
    let asked = Arc::new(AtomicBool::new(false));
    let seen = asked.clone();
    let hub = Hub::new(f.data.clone(), move || seen.store(true, Ordering::SeqCst));
    install(&f, "0.93.0-261220.1");
    f.hub.create(&f.work, "Meteo", "").unwrap();
    f.hub.create(&f.work, "Radio", "").unwrap();
    clear_string_catalogs();
    add_string_catalog(StringCatalog::parse(STRINGS).unwrap());
    set_system_locale(Locale::new("en-US"));
    let program = Program::new(HUB_VK);
    program.set_system(Rc::new(Host(hub)));
    program.set_model(veka_hub::model("projects", "", ""));
    let mut s = Surface::new(program.view(HUB_VIEW));
    s.resize(Size::new(1040.0, 680.0), 1.0);
    s.set_reduce_motion(true);
    s.frame();
    assert!(s.texts().iter().any(|t| t == "Radio"));
    click_text(&mut s, "More");
    asked.store(false, Ordering::SeqCst);
    click_text(&mut s, "Remove from the list");
    assert!(asked.load(Ordering::SeqCst), "the page is asked for again");
    s.refresh();
    s.frame();
    let names = s.texts();
    assert!(names.iter().any(|t| t == "Meteo"), "{names:?}");
    assert!(!format!("{:?}", f.hub.state()).contains("Radio"));
}

/// The list of the Library and the page of a package are never drawn together, with or without motion.
#[test]
fn the_library_shows_one_page_at_a_time() {
    use veka::graphics::DrawCommand;
    for reduced in [false, true] {
        let mut f = fixture(if reduced { "library-still" } else { "library-moves" });
        f.hub = with_catalogue(&f);
        clear_string_catalogs();
        add_string_catalog(StringCatalog::parse(STRINGS).unwrap());
        set_system_locale(Locale::new("en-US"));
        let program = Program::new(HUB_VK);
        program.set_system(Rc::new(Host(f.hub.clone())));
        program.set_model(veka_hub::model("library", "", ""));
        let mut s = Surface::new(program.view(HUB_VIEW));
        s.resize(Size::new(1040.0, 680.0), 1.0);
        s.set_reduce_motion(reduced);
        let mut now = 10_000u64;
        let mut settle = |s: &mut Surface| {
            for _ in 0..90 {
                now += 16;
                s.frame_at(veka::foundation::Instant::from_nanos(now * 1_000_000));
            }
        };
        settle(&mut s);
        // What is drawn: a view on its way out is no longer in `texts()`.
        let texts = |s: &Surface| {
            let drawn = s.draw_list().commands.iter();
            drawn.filter(|c| matches!(c, DrawCommand::Glyphs(_))).count()
        };
        let list = texts(&s);
        click_text(&mut s, "Sparks");
        let coming = texts(&s);
        assert!(
            s.texts().iter().any(|t| t.starts_with("Identifier:")),
            "{:?}",
            s.texts()
        );
        settle(&mut s);
        assert_eq!(coming, texts(&s), "the list is gone at once (reduced: {reduced})");
        // Back: the top bar has a « Library » too (its menu for small windows holds a second).
        click_nth_text(&mut s, "Library", 2);
        assert_eq!(texts(&s), list, "the page is gone at once (reduced: {reduced})");
    }
}

/// "Add to project…" lists the projects, those the add-on is in marked, and closes.
#[test]
fn an_add_on_offers_the_projects() {
    let mut f = fixture("library-add");
    f.hub = with_catalogue(&f);
    for name in ["Atlas", "Boreal"] {
        let project = Project::create(&f.work, name, Layout::Folder).unwrap();
        f.hub.add(project.root()).unwrap();
        if name == "Atlas" {
            let addon = f.work.join("sparks");
            fs::create_dir_all(&addon).unwrap();
            fs::write(
                addon.join("addon.vk"),
                "{ id: \"ada/sparks\", name: \"Sparks\", version: \"1.0.0\", entry: \"a.vk\" }",
            )
            .unwrap();
            fs::write(addon.join("a.vk"), "view A {}").unwrap();
            let mut project = Project::open(project.root()).unwrap();
            veka_project::packages::add_to_project(&addon, &mut project).unwrap();
        }
    }
    clear_string_catalogs();
    add_string_catalog(StringCatalog::parse(STRINGS).unwrap());
    set_system_locale(Locale::new("en-US"));
    let program = Program::new(HUB_VK);
    program.set_system(Rc::new(Host(f.hub.clone())));
    program.set_model(veka_hub::model("library", "", ""));
    let mut s = Surface::new(program.view(HUB_VIEW));
    s.resize(Size::new(1040.0, 680.0), 1.0);
    s.frame();
    s.frame();
    click_text(&mut s, "Add to project…");
    for i in 0..90u64 {
        s.frame_at(veka::foundation::Instant::from_nanos(
            10_000_000_000 + i * 16_000_000,
        ));
    }
    assert_eq!(Program::take_runtime_error(), None);
    snapshot(&mut s, "library-add-to-project");
    let texts = s.texts();
    let count = |t: &str| texts.iter().filter(|x| *x == t).count();
    assert_eq!((count("Atlas"), count("Boreal")), (1, 1), "{texts:?}");
    assert_eq!((count("In the project"), count("Add")), (1, 1), "{texts:?}");
    assert!(texts.iter().any(|t| t == "Add Sparks to a project"), "{texts:?}");
}

/// Veka's window as it opens, `millis` after its first frame.
fn opening(f: &Fixture, model: Val) -> (Surface, impl Fn(&mut Surface, u64)) {
    opening_in(f, model, false)
}

fn opening_in(f: &Fixture, model: Val, reduce_motion: bool) -> (Surface, impl Fn(&mut Surface, u64)) {
    clear_string_catalogs();
    set_system_locale(Locale::new("en-US"));
    let program = Program::new(&[AURORA_VK, OPENING_VK, HUB_VK].join("\n"));
    assert!(program.errors().is_empty(), "{:?}", program.errors());
    program.set_system(Rc::new(Host(f.hub.clone())));
    program.set_model(model);
    let mut s = Surface::new(program.view(LAUNCH_VIEW));
    s.resize(Size::new(1040.0, 680.0), 1.0);
    s.set_reduce_motion(reduce_motion);
    let at = |s: &mut Surface, millis: u64| {
        // The clock of the app started before the window.
        s.frame_at(veka::foundation::Instant::from_nanos((500 + millis) * 1_000_000));
        assert_eq!(Program::take_runtime_error(), None);
    };
    at(&mut s, 0);
    (s, at)
}

fn plays(s: &Surface) -> bool {
    s.texts().iter().any(|t| t == "Veka")
}

#[test]
fn the_opening_plays_over_the_window_then_leaves() {
    let f = fixture("opening");
    install(&f, "0.93.0-261220.1");
    f.hub.create(&f.work, "Meteo", "").unwrap();
    let (mut s, at) = opening(&f, veka_hub::model("projects", "", ""));
    assert!(plays(&s));
    assert!(
        s.texts().iter().any(|t| t == "Meteo"),
        "the page is ready behind it"
    );
    for i in 1..=13 {
        at(&mut s, i * 100);
        assert!(plays(&s), "at {} ms", i * 100);
        if [2, 11, 13].contains(&i) {
            dump(&s, &format!("opening-{}", i * 100), 1.0);
        }
    }
    for i in 14..=22 {
        at(&mut s, i * 100);
    }
    assert!(!plays(&s), "{:?}", s.texts());
}

#[test]
fn a_click_or_escape_skips_the_opening() {
    use veka::foundation::{Key, Modifiers};
    use veka::ui::{InputEvent, PointerButton};
    let f = fixture("skip");
    let click = |s: &mut Surface| {
        // On « Open… » of the page behind: the opening takes the click.
        let position = veka::prelude::Point::new(900.0, 80.0);
        for event in [
            InputEvent::PointerDown {
                position,
                button: PointerButton::Primary,
            },
            InputEvent::PointerUp {
                position,
                button: PointerButton::Primary,
            },
        ] {
            s.handle(event);
        }
    };
    let escape = |s: &mut Surface| {
        s.handle(InputEvent::Key {
            key: Key::Escape,
            modifiers: Modifiers::NONE,
            pressed: true,
            repeat: false,
        });
    };
    for (by, skip) in [("click", &click as &dyn Fn(&mut Surface)), ("Escape", &escape)] {
        let (mut s, at) = opening(&f, veka_hub::model("projects", "", ""));
        at(&mut s, 200);
        assert!(plays(&s));
        skip(&mut s);
        at(&mut s, 220);
        // It fades, without waiting for its end.
        for i in 23..=70 {
            at(&mut s, i * 10);
        }
        assert!(!plays(&s), "{by}: {:?}", s.texts());
    }
}

#[test]
fn a_problem_or_a_link_shows_at_once() {
    let f = fixture("no-opening");
    for model in [
        veka_hub::model("projects", "The project's .veka file has errors.", ""),
        veka_hub::model("library", "", "ada/sparks"),
        veka_hub::model("library", "", ""),
    ] {
        let (s, _) = opening(&f, model);
        assert!(!plays(&s), "{:?}", s.texts());
    }
}

/// How much is drawn in the first frames of the window. `late`: motion is reduced right after the first one.
fn drawn(f: &Fixture, plays: bool, late: bool) -> Vec<usize> {
    let model = Val::record([
        ("page", Val::from("projects")),
        ("problem", Val::from("")),
        ("package", Val::from("")),
        ("opening", Val::Bool(plays)),
    ]);
    let (mut s, at) = opening_in(f, model, !late);
    let size = |s: &Surface| format!("{:?}", s.draw_list()).len();
    let mut sizes = if late { vec![] } else { vec![size(&s)] };
    s.set_reduce_motion(true);
    for i in 1..=10 {
        at(&mut s, i * 16);
        sizes.push(size(&s));
    }
    sizes
}

/// What is drawn is the page alone, not only what the tree holds: a view that fades out has left it already.
#[test]
fn with_reduced_motion_the_opening_does_not_flash() {
    let f = fixture("reduced");
    for late in [false, true] {
        let (with, without) = (drawn(&f, true, late), drawn(&f, false, late));
        for (a, b) in with.iter().zip(&without) {
            assert!(a.abs_diff(*b) < 200, "late: {late}, {with:?}, {without:?}");
        }
    }
}

/// On macOS the project double-clicked in the Finder arrives once Veka runs, before its window or after.
#[test]
fn a_project_from_the_finder_opens_without_the_opening() {
    for before in [true, false] {
        let f = fixture(if before { "finder-before" } else { "finder-after" });
        install(&f, "0.93.0-261220.1");
        f.hub.create(&f.work, "Meteo", "").unwrap();
        let project = f.launches.borrow_mut().pop().unwrap().1;
        clear_string_catalogs();
        set_system_locale(Locale::new("en-US"));
        let files = veka_system::LaunchFiles::default();
        let program = Program::new(&[AURORA_VK, OPENING_VK, HUB_VK].join("\n"));
        program.set_system(Rc::new(Running(f.hub.clone(), files.clone())));
        program.set_model(veka_hub::model("projects", "", ""));
        let arrives = || {
            files
                .borrow_mut()
                .push(project.to_string_lossy().replace('\\', "/"));
            program.set_model(program.model());
        };
        if before {
            arrives();
        }
        let mut s = Surface::new(program.view(LAUNCH_VIEW));
        s.resize(Size::new(1040.0, 680.0), 1.0);
        let at = |s: &mut Surface, millis: u64| {
            s.frame_at(veka::foundation::Instant::from_nanos(millis * 1_000_000));
            assert_eq!(Program::take_runtime_error(), None);
        };
        at(&mut s, 0);
        assert_eq!(plays(&s), !before);
        if !before {
            arrives();
        }
        for i in 1..=50 {
            at(&mut s, i * 10);
        }
        assert!(!plays(&s), "{:?}", s.texts());
        assert_eq!(f.launches.borrow().len(), 1, "it opens in its editor, once");
    }
}

/// `run` already opened, or failed to open, what the arguments gave: the window does not do it again.
#[test]
fn a_project_that_did_not_open_is_not_opened_again() {
    let f = fixture("not-again");
    install(&f, "0.93.0-261220.1");
    f.hub.create(&f.work, "Meteo", "").unwrap();
    let project = f.launches.borrow_mut().pop().unwrap().1;
    let files = veka_system::LaunchFiles::default();
    files
        .borrow_mut()
        .push(project.to_string_lossy().replace('\\', "/"));
    let program = Program::new(&[AURORA_VK, OPENING_VK, HUB_VK].join("\n"));
    program.set_system(Rc::new(Running(f.hub.clone(), files)));
    program.set_model(veka_hub::model("projects", "It can't be opened.", ""));
    let mut s = Surface::new(program.view(LAUNCH_VIEW));
    s.resize(Size::new(1040.0, 680.0), 1.0);
    s.frame();
    s.frame();
    assert!(f.launches.borrow().is_empty());
}

/// A surface on the hub's `page`, in `locale`.
fn hub_page(f: &Fixture, page: &str, locale: &str) -> Surface {
    clear_string_catalogs();
    add_string_catalog(StringCatalog::parse(STRINGS).unwrap());
    set_system_locale(Locale::new(locale));
    let program = Program::new(HUB_VK);
    program.set_system(Rc::new(Host(f.hub.clone())));
    program.set_model(veka_hub::model(page, "", ""));
    let mut s = Surface::new(program.view(HUB_VIEW));
    s.resize(Size::new(1040.0, 680.0), 1.0);
    s.frame();
    s.frame();
    s
}

/// The editor is offered at first launch, never required.
#[test]
fn veka_is_used_without_its_editor() {
    let f = fixture("no-editor");
    f.hub.set_new_folder(&f.work).unwrap();
    f.hub
        .set_release(found_editor(release(&f.work, "0.94.0-261222.1")));
    let mut s = hub_page(&f, "projects", "en-US");
    click_text(&mut s, "Continue without the editor");
    s.refresh();
    s.frame();
    let shown = s.texts();
    assert!(shown.iter().any(|t| t == "No projects yet"), "{shown:?}");
    assert!(!shown.iter().any(|t| t.starts_with("Install")), "{shown:?}");
    // Remembered, and a project can be created without it: nothing opens.
    assert!(matches!(field(&f.hub.state(), "welcome"), Val::Bool(false)));
    f.hub.create(&f.work, "Meteo", "").unwrap();
    assert!(f.launches.borrow().is_empty());
    let shown = texts_named(&f, "projects", "projects-no-editor", "en-US");
    for expected in ["Meteo", "Install Veka Editor to open your projects."] {
        assert!(shown.iter().any(|t| t == expected), "{expected}: {shown:?}");
    }
}

/// A new project needs no decision: its name and its folder have a value, and both can be changed.
#[test]
fn a_new_project_has_a_free_name_and_a_folder_that_is_remembered() {
    let f = fixture("new-project");
    install(&f, "0.93.0-261220.1");
    let new = |name: &str| text(&field(&field(&f.hub.state(), "new"), name));
    assert!(new("folder").ends_with("Veka"), "{}", new("folder"));

    f.hub.set_new_folder(&f.work).unwrap();
    assert_eq!(new("folder"), f.work.to_string_lossy());
    assert_eq!(new("name"), "MyApp");
    f.hub.create(&f.work, "MyApp", "").unwrap();
    assert_eq!(new("name"), "MyApp2");
    // A folder that was deleted is not proposed again.
    f.hub.set_new_folder(&f.work.join("gone")).unwrap();
    assert!(new("folder").ends_with("Veka"), "{}", new("folder"));
    // As the page asks for it.
    let source = format!(
        "view App {{ Text(hubNewFolder({:?})) }}",
        f.work.to_string_lossy()
    );
    let program = Program::new(&source);
    program.set_system(Rc::new(Host(f.hub.clone())));
    Surface::new(program.view("App")).frame();
    assert_eq!(Program::take_runtime_error(), None);
    assert_eq!(new("folder"), f.work.to_string_lossy());
    // The folder is created with its first project.
    f.hub.create(&f.work.join("Veka"), "Radio", "").unwrap();
    assert!(f.work.join("Veka").is_dir());

    f.hub.set_new_folder(&f.work).unwrap();
    let mut s = hub_page(&f, "projects", "en-US");
    click_text(&mut s, "New project");
    settle(&mut s);
    snapshot(&mut s, "projects-new-en-US");
    let shown = s.texts();
    for expected in ["Change…", "Create", "Cancel"] {
        assert!(shown.iter().any(|t| t == expected), "{expected}: {shown:?}");
    }
    click_text(&mut s, "Create");
    let projects = items(&field(&f.hub.state(), "projects"));
    assert_eq!(text(&field(&projects[0], "name")), "MyApp2");
}

/// A project shows its icon, or a cover with its first letter that never changes.
#[test]
fn a_project_shows_its_icon_or_its_letter() {
    let f = fixture("covers");
    install(&f, "0.93.0-261220.1");
    for name in ["Atlas", "Boreal", "Meteo", "radio"] {
        f.hub.create(&f.work, name, "").unwrap();
    }
    let first = || items(&field(&f.hub.state(), "projects")).remove(0);
    assert_eq!(text(&field(&first(), "letter")), "R");
    assert!(matches!(field(&first(), "hasIcon"), Val::Bool(false)));
    assert!(matches!(field(&first(), "opening"), Val::Bool(true)));

    let path = text(&field(&first(), "path"));
    let mut project = veka_project::Project::open(Path::new(&path)).unwrap();
    let icon = project.root().join("icon.png");
    let mut encoder = png::Encoder::new(fs::File::create(&icon).unwrap(), 2, 2);
    encoder.set_color(png::ColorType::Rgba);
    let pixels = [220, 60, 40, 255].repeat(4);
    encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
    project.manifest.icone = Some("icon.png".into());
    project.save().unwrap();
    assert!(matches!(field(&first(), "hasIcon"), Val::Bool(true)));

    let mut s = hub_page(&f, "projects", "en-US");
    settle(&mut s);
    s.set_system_appearance(veka::ui::ColorScheme::Dark, None);
    snapshot(&mut s, "projects-dark-en-US");
}

/// The switch of a developer tool that is on removes every version of it, once confirmed.
#[test]
fn a_developer_tool_is_removed_with_its_switch() {
    let f = fixture("switch");
    for id in ["0.93.0-261220.1", "0.94.0-261222.1"] {
        let release = release_of(&f.work, Part::Cli, id);
        f.hub
            .set_release(Check::Ready(vec![(Part::Cli, release.clone())]));
        f.hub.install_now(Part::Cli, &release);
    }
    assert_eq!(Store::of(&f.data, Part::Cli).list().len(), 2);
    let mut s = hub_page(&f, "settings", "en-US");
    settle(&mut s);
    snapshot(&mut s, "settings-cli-en-US");
    // The other tool, available and not installed: its switch is off, and seen.
    f.hub.set_release(Check::Ready(vec![
        (Part::Cli, release_of(&f.work, Part::Cli, "0.94.0-261222.1")),
        (Part::Sdk, release_of(&f.work, Part::Sdk, "0.94.0-261222.1")),
    ]));
    s.refresh();
    settle(&mut s);
    assert_eq!(s.rects_of("Toggle").len(), 2);
    snapshot(&mut s, "settings-switches-en-US");
    s.resize(Size::new(1040.0, 680.0), 1.0);
    s.frame();
    let position = s.rects_of("Toggle")[0].center();
    click_at(&mut s, position);
    settle(&mut s);
    snapshot(&mut s, "settings-remove-en-US");
    assert_eq!(
        Store::of(&f.data, Part::Cli).list().len(),
        2,
        "not before it is confirmed"
    );
    s.resize(Size::new(1040.0, 680.0), 1.0);
    s.frame();
    click_text(&mut s, "Remove");
    assert!(Store::of(&f.data, Part::Cli).list().is_empty());
}

/// The edge of a card bends what is beside it: a title right above must not show there as colored dashes.
#[test]
fn a_title_above_a_card_does_not_show_in_its_edge() {
    let Ok(gpu) = veka_render_wgpu::Gpu::headless() else {
        return;
    };
    let program = Program::new(
        r#"
view App {
    VStack(alignment: .leading, spacing: .small) {
        Text("Add-ons and plugins gpgpgp").font(.headline)
        GroupBox { Text(" ").frame(width: 260, height: 90) }
    }
    .padding(.xl)
}
"#,
    );
    assert!(program.errors().is_empty(), "{:?}", program.errors());
    let mut s = Surface::new(program.view("App"));
    s.resize(Size::new(360.0, 220.0), 2.0);
    s.frame();
    s.frame();
    let card = s.rects_of("GroupBox")[0];
    let frame = veka_render_wgpu::FrameInfo {
        width: 720,
        height: 440,
        scale: 2.0,
    };
    let bytes = veka_render_wgpu::render_to_rgba(&gpu, s.draw_list(), frame);
    let mut most = 0;
    for y in (card.y() * 2.0) as usize..(card.y() * 2.0) as usize + 12 {
        for x in ((card.x() + 20.0) * 2.0) as usize..((card.max_x() - 20.0) * 2.0) as usize {
            let p = &bytes[(y * 720 + x) * 4..][..3];
            most = most.max(p.iter().max().unwrap() - p.iter().min().unwrap());
        }
    }
    // The window and the matter are grays, a little blue at most.
    assert!(most < 24, "a color {most} strong in the edge of the card");
}
