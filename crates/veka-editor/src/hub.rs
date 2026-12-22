//! The editor's side of Veka, the hub: the projects it opens are listed there, and when Veka installed it
//! (it runs from `Editors/`), updates are Veka's job.

use std::path::Path;
use std::process::Command;

use veka::lang::{System, Val};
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

/// Whether Veka installed the program `exe`: it is in the `Editors` of the data folder `data`.
pub fn installed_by_veka(data: &Path, exe: &Path) -> bool {
    match (data.join("Editors").canonicalize(), exe.canonicalize()) {
        (Ok(editors), Ok(exe)) => exe.starts_with(editors),
        _ => false,
    }
}

/// Starts Veka, where it last ran from.
pub fn open_hub(data: &Path) -> Result<(), String> {
    let program = veka_install::recorded_hub(data).ok_or("Veka isn't installed")?;
    // From an app bundle, `open` brings Veka's window to the front.
    let app = program
        .ancestors()
        .nth(3)
        .filter(|a| cfg!(target_os = "macos") && a.extension().is_some_and(|e| e == "app"));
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
