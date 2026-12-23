//! The recent projects, shared by Veka and Veka Editor: `projects.json` in [`crate::data_dir`], newest
//! first. Each project remembers the editor version it was last opened with.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const FILE: &str = "projects.json";

/// A project that was opened.
#[derive(Clone, Debug, PartialEq)]
pub struct Recent {
    /// The `.veka` file (Windows, Linux) or package folder (macOS).
    pub path: PathBuf,
    pub name: String,
    /// When it was last opened, in seconds since 1970.
    pub opened: u64,
    /// The editor version it uses ([`crate::releases::Version::id`]).
    pub editor: Option<String>,
}

/// The current time, in seconds since 1970.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Whether two paths name the same project.
pub fn same(a: &Path, b: &Path) -> bool {
    let key = |p: &Path| {
        let s = p.to_string_lossy().replace('\\', "/");
        let s = s.trim_end_matches('/').to_string();
        if cfg!(windows) { s.to_lowercase() } else { s }
    };
    key(a) == key(b)
}

/// The list in `data`. A file that cannot be read is kept aside as `projects.json.bad`.
pub fn load(data: &Path) -> Vec<Recent> {
    let file = data.join(FILE);
    let Ok(text) = fs::read_to_string(&file) else {
        return Vec::new();
    };
    let Ok(serde_json::Value::Array(items)) = serde_json::from_str(&text) else {
        let _ = fs::rename(&file, data.join("projects.json.bad"));
        return Vec::new();
    };
    let mut list: Vec<Recent> = items
        .iter()
        .filter_map(|p| {
            Some(Recent {
                path: PathBuf::from(p["path"].as_str()?),
                name: p["name"].as_str()?.to_string(),
                opened: p["opened"].as_u64().unwrap_or(0),
                editor: p["editor"].as_str().map(str::to_string),
            })
        })
        .collect();
    list.sort_by_key(|p| std::cmp::Reverse(p.opened));
    list
}

/// Writes the list, through a temporary file so that a reader never sees half of it.
pub fn save(data: &Path, list: &[Recent]) -> Result<(), String> {
    let err = |e: std::io::Error| format!("{}: {e}", data.join(FILE).display());
    fs::create_dir_all(data).map_err(err)?;
    let json: Vec<serde_json::Value> = list
        .iter()
        .map(|p| {
            serde_json::json!({
                "path": p.path.to_string_lossy(),
                "name": p.name,
                "opened": p.opened,
                "editor": p.editor,
            })
        })
        .collect();
    let tmp = data.join(format!("{FILE}.{}.tmp", std::process::id()));
    fs::write(
        &tmp,
        serde_json::to_string_pretty(&json).map_err(|e| e.to_string())?,
    )
    .map_err(err)?;
    fs::rename(&tmp, data.join(FILE)).map_err(err)
}

/// Records that the project at `path` was opened now, with the editor `editor` (`None` keeps the one
/// it had).
pub fn touch(data: &Path, path: &Path, name: &str, editor: Option<&str>) -> Result<(), String> {
    let mut list = load(data);
    let before = list
        .iter()
        .find(|p| same(&p.path, path))
        .and_then(|p| p.editor.clone());
    list.retain(|p| !same(&p.path, path));
    list.insert(
        0,
        Recent {
            path: path.to_path_buf(),
            name: name.to_string(),
            opened: now(),
            editor: editor.map(str::to_string).or(before),
        },
    );
    save(data, &list)
}

/// Removes the project from the list; its files are not touched.
pub fn forget(data: &Path, path: &Path) -> Result<(), String> {
    let mut list = load(data);
    list.retain(|p| !same(&p.path, path));
    save(data, &list)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("veka-install-projects-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_last_opened_comes_first_and_keeps_its_editor() {
        let d = tmp("order");
        touch(&d, Path::new("/p/A/A.veka"), "A", Some("0.91.0")).unwrap();
        touch(&d, Path::new("/p/B/B.veka"), "B", None).unwrap();
        touch(&d, Path::new("/p/A/A.veka"), "A", None).unwrap();
        let list = load(&d);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "A");
        assert_eq!(list[0].editor.as_deref(), Some("0.91.0"));
        assert_eq!(list[1].editor, None);
        forget(&d, Path::new("/p/A/A.veka")).unwrap();
        assert_eq!(load(&d).len(), 1);
    }

    #[test]
    fn a_broken_list_is_kept_aside() {
        let d = tmp("broken");
        fs::write(d.join(FILE), "{ not json").unwrap();
        assert!(load(&d).is_empty());
        assert_eq!(
            fs::read_to_string(d.join("projects.json.bad")).unwrap(),
            "{ not json"
        );
        touch(&d, Path::new("/p/A.veka"), "A", None).unwrap();
        assert_eq!(load(&d).len(), 1);
    }
}
