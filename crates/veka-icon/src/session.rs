//! What the page works on: the project opened in Icon Creator and its icon. Every edit of the icon is
//! saved to its file.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

use veka_project::Project;

use crate::export::ICON_FILE;
use crate::model::{Icon, Layer};

#[derive(Clone, Debug, Default)]
pub(crate) struct Session {
    /// What [`Project::open`] takes; `None`: no project yet.
    pub project: Option<PathBuf>,
    pub name: String,
    pub root: PathBuf,
    pub icon: Icon,
    /// The layer shown in the inspector (`None`: the background).
    pub selected: Option<usize>,
}

impl Session {
    /// Saves the icon into its project.
    pub fn save(&self) -> Result<(), String> {
        match &self.project {
            Some(_) => self.icon.save(&self.root.join(ICON_FILE)),
            None => Ok(()),
        }
    }
}

thread_local! {
    /// Kept while the page is closed.
    pub(crate) static SESSION: RefCell<Session> = RefCell::default();
}

/// Makes `path`'s project the one the page works on, with its icon, or a first one if it has none. Nothing
/// is written until the icon changes. A file that cannot be read is left alone.
pub fn open_project(path: &Path) -> Result<(), String> {
    let project = Project::open(path).map_err(|e| format!("{}: {e:?}", path.display()))?;
    let file = project.resolve(ICON_FILE);
    let icon = if file.exists() {
        Icon::load(&file)?
    } else {
        Icon {
            layers: vec![Layer::symbol("star.fill")],
            ..Icon::default()
        }
    };
    SESSION.set(Session {
        project: Some(path.to_path_buf()),
        name: project.manifest.nom.clone(),
        root: project.root().to_path_buf(),
        selected: icon.layers.len().checked_sub(1),
        icon,
    });
    Ok(())
}

/// Copies `file` into the assets folder `assets`, and returns its name there: the file's, with a number
/// when another file has it.
pub fn add_asset(assets: &Path, file: &Path) -> Result<String, String> {
    let said = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    let bytes = fs::read(file).map_err(|e| said(file, e))?;
    let stem = file.file_stem().unwrap_or_default().to_string_lossy();
    let extension = file
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    fs::create_dir_all(assets).map_err(|e| said(assets, e))?;
    for i in 1.. {
        let name = match i {
            1 => format!("{stem}.{extension}"),
            _ => format!("{stem}-{i}.{extension}"),
        };
        let target = assets.join(&name);
        match fs::read(&target) {
            Ok(there) if there == bytes => return Ok(name),
            Ok(_) => continue,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                fs::write(&target, &bytes).map_err(|e| said(&target, e))?;
                return Ok(name);
            }
            Err(e) => return Err(said(&target, e)),
        }
    }
    unreachable!("some number is free")
}
