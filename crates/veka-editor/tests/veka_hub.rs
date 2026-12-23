//! The editor's side of Veka, the hub: the projects it opens are listed there, and when Veka installed it,
//! updates are Veka's job.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use veka::lang::{System, Val};
use veka_editor::hub;
use veka_editor::update::{Status, Updater};
use veka_install::projects;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("veka-editor-hub-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn text(s: impl AsRef<str>) -> Val {
    Val::from(s.as_ref())
}

#[test]
fn the_projects_opened_or_created_are_listed() {
    let d = tmp("projects");
    let data = d.join("data");
    let dir = d.to_string_lossy().replace('\\', "/");
    let made = hub::project_call(&data, "createProject", &[text(&dir), text("Meteo")])
        .unwrap()
        .unwrap();
    // A folder, or a `.veka` package on macOS.
    let Val::Record(fields) = &made else {
        panic!("not a project: {made:?}")
    };
    let root = fields
        .iter()
        .find(|(k, _)| k.as_ref() == "root")
        .unwrap()
        .1
        .clone();
    let list = projects::load(&data);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].name, "Meteo");
    assert!(list[0].path.exists());
    // Opened again, by its folder: still one entry.
    hub::project_call(&data, "openProject", &[root]).unwrap().unwrap();
    assert_eq!(projects::load(&data).len(), 1);
    // A failure is passed on and nothing is listed; other functions are not ours.
    assert!(
        hub::project_call(&data, "openProject", &[text(format!("{dir}/nothing"))])
            .unwrap()
            .is_err()
    );
    assert_eq!(projects::load(&data).len(), 1);
    assert!(hub::project_call(&data, "readFile", &[text(&dir)]).is_none());
}

#[test]
fn an_editor_in_editors_was_installed_by_veka() {
    let d = tmp("managed");
    let installed = d.join("Editors/0.95.0-261223.1");
    let elsewhere = d.join("Program Files");
    for dir in [&installed, &elsewhere] {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("VekaEditor"), "").unwrap();
    }
    assert!(hub::installed_by_veka(&d, &installed.join("VekaEditor")));
    assert!(!hub::installed_by_veka(&d, &elsewhere.join("VekaEditor")));
    assert!(!hub::installed_by_veka(&d, Path::new("/nowhere/VekaEditor")));
}

#[test]
fn the_command_on_its_own_opens_the_installed_editor() {
    let d = tmp("command");
    let cli = d.join("CLI/0.109.0-261224.1/bin");
    fs::create_dir_all(&cli).unwrap();
    let veka = cli.join("veka");
    fs::write(&veka, "").unwrap();
    // It is Veka's: it looks for no update of its own.
    assert!(hub::installed_by_veka(&d, &veka));
    // Without an editor, the command runs its own.
    assert_eq!(hub::editor_for_command(&d, &veka), None);
    let editor = d.join("Editors/0.108.0-261223.1");
    let exe = veka_install::installs::editor_exe(&editor);
    fs::create_dir_all(exe.parent().unwrap()).unwrap();
    fs::write(&exe, "").unwrap();
    assert_eq!(hub::editor_for_command(&d, &veka), Some(exe.clone()));
    // The command that came with an editor runs its own.
    let in_editor = editor.join("bin");
    fs::create_dir_all(&in_editor).unwrap();
    fs::write(in_editor.join("veka"), "").unwrap();
    assert_eq!(hub::editor_for_command(&d, &in_editor.join("veka")), None);
}

#[test]
fn installed_by_veka_checking_for_updates_opens_veka() {
    let opened = Arc::new(AtomicU32::new(0));
    let count = opened.clone();
    let updater = Updater::new(|| {}).with_hub(move || {
        count.fetch_add(1, Ordering::SeqCst);
    });
    assert_eq!(updater.status(), Status::Managed);
    // At launch: nothing is looked for, and Veka stays closed.
    updater.check();
    assert_eq!(updater.status(), Status::Managed);
    assert_eq!(opened.load(Ordering::SeqCst), 0);
    updater.call("checkForUpdates", &[]).unwrap().unwrap();
    assert_eq!(opened.load(Ordering::SeqCst), 1);
}

#[test]
fn veka_is_found_where_it_last_ran() {
    let d = tmp("where");
    assert!(hub::open_hub(&d).is_err());
    let program = d.join("Veka");
    veka_install::record_hub(&d, &program).unwrap();
    // It was moved or removed since: said, not started.
    assert!(hub::open_hub(&d).is_err());
    fs::write(&program, "").unwrap();
    assert_eq!(veka_install::recorded_hub(&d), Some(program));
}
