//! The editor's side of Veka, the hub: the projects it opens are listed there, and when Veka installed it
//! (it runs from `Editors/`, or from the command's `CLI/`), updates are Veka's job.

use std::path::{Path, PathBuf};
use std::process::Command;

use veka::lang::{System, Val};
use veka_install::installs::{Installed, Store};
use veka_install::projects;
use veka_install::releases::Version;
use veka_project::Project;

/// `openProject` and `createProject`, listing the project in Veka with this editor's version. `None` for
/// other functions.
pub fn project_call(data: &Path, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
    if !matches!(name, "openProject" | "createProject") {
        return None;
    }
    let result = veka_system::FsSystem::new().call(name, args)?;
    let root = match &result {
        Ok(Val::Record(fields)) => fields.iter().find_map(|(k, v)| match v {
            Val::Str(root) if k.as_ref() == "root" => Some(root.clone()),
            _ => None,
        }),
        _ => None,
    };
    if let Some(Ok(p)) = root.map(|root| Project::open(Path::new(root.as_ref()))) {
        let version = Version::current().map(|v| v.id());
        // The list is a convenience: failing to write it doesn't stop the work.
        let _ = projects::touch(data, p.document_path(), &p.manifest.nom, version.as_deref());
    }
    Some(result)
}

/// Whether Veka installed the program `exe`: it is in the `Editors` or the `CLI` of the data folder `data`.
pub fn installed_by_veka(data: &Path, exe: &Path) -> bool {
    is_in(&data.join("Editors"), exe) || is_in(&data.join("CLI"), exe)
}

/// For the veka command installed on its own (`command`, in `CLI/`): the newest editor Veka installed, which
/// `veka editor` opens rather than its own, that has no player to export with.
pub fn editor_for_command(data: &Path, command: &Path) -> Option<PathBuf> {
    if !is_in(&data.join("CLI"), command) {
        return None;
    }
    Store::new(data).list().first().map(Installed::exe)
}

/// [`editor_for_command`] for the running program.
pub fn editor_for_this_command() -> Option<PathBuf> {
    editor_for_command(&veka_install::data_dir()?, &std::env::current_exe().ok()?)
}

fn is_in(folder: &Path, program: &Path) -> bool {
    match (folder.canonicalize(), program.canonicalize()) {
        (Ok(folder), Ok(program)) => program.starts_with(folder),
        _ => false,
    }
}

/// Starts Veka, where it last ran from.
pub fn open_hub(data: &Path) -> Result<(), String> {
    let program = veka_install::recorded_hub(data).ok_or("Veka isn't installed")?;
    // From an app bundle, `open` brings Veka's window to the front.
    let app = veka_install::update::app_bundle(&program).filter(|_| cfg!(target_os = "macos"));
    let mut command = match app {
        Some(app) => {
            let mut c = Command::new("/usr/bin/open");
            c.arg(app);
            c
        }
        None => Command::new(&program),
    };
    command
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("{}: {e}", program.display()))
}
