//! The versions of Veka Editor installed side by side, in `Editors/<version>/` of [`crate::data_dir`].
//! `Editors/current` points to the newest one, so that `PATH`, `VEKA_SDK` and shortcuts stay put.
//!
//! A version is installed in a staging folder, then renamed: a failed installation is never listed.

use std::fs;
use std::path::{Path, PathBuf};

use crate::releases::{Version, sha256_file};

/// The link to the newest installed version.
pub const CURRENT: &str = "current";

/// The editor's program inside a version's folder.
pub fn editor_exe(dir: &Path) -> PathBuf {
    if cfg!(windows) {
        dir.join("VekaEditor.exe")
    } else if cfg!(target_os = "macos") {
        dir.join("VekaEditor.app/Contents/MacOS/VekaEditor")
    } else {
        dir.join("VekaEditor")
    }
}

/// An installed version of the editor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Editor {
    pub version: Version,
    pub dir: PathBuf,
}

impl Editor {
    pub fn id(&self) -> String {
        self.version.id()
    }

    pub fn exe(&self) -> PathBuf {
        editor_exe(&self.dir)
    }
}

/// The folder of the installed versions.
#[derive(Clone, Debug)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    /// `Editors` in the data folder `data`.
    pub fn new(data: &Path) -> Self {
        Self {
            dir: data.join("Editors"),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The installed versions, newest first.
    pub fn list(&self) -> Vec<Editor> {
        let mut list: Vec<Editor> = fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let version = Version::from_id(e.file_name().to_str()?)?;
                let dir = e.path();
                editor_exe(&dir).is_file().then_some(Editor { version, dir })
            })
            .collect();
        list.sort_by_key(|e| std::cmp::Reverse(e.version));
        list
    }

    pub fn get(&self, id: &str) -> Option<Editor> {
        self.list().into_iter().find(|e| e.id() == id)
    }

    /// Installs the editor archive `zip` as `version`, after checking its SHA-256 sum when given.
    /// Installing a version that is already there replaces it.
    pub fn install(&self, zip: &Path, version: Version, sha256: Option<&str>) -> Result<Editor, String> {
        if let Some(expected) = sha256
            && !sha256_file(zip)?.eq_ignore_ascii_case(expected)
        {
            return Err("the downloaded file is damaged (SHA-256 mismatch)".into());
        }
        let id = version.id();
        let staging = self.dir.join(format!(".installing-{id}"));
        let _ = fs::remove_dir_all(&staging);
        fs::create_dir_all(&staging).map_err(|e| format!("{}: {e}", staging.display()))?;
        let done = unzip(zip, &staging).and_then(|()| {
            if !editor_exe(&staging).is_file() {
                return Err("the archive holds no editor".into());
            }
            let dir = self.dir.join(&id);
            if dir.exists() {
                self.delete(&dir)?;
            }
            fs::rename(&staging, &dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            Ok(Editor { version, dir })
        });
        if done.is_err() {
            let _ = fs::remove_dir_all(&staging);
        }
        let editor = done?;
        self.repoint_current()?;
        Ok(editor)
    }

    /// Removes an installed version. Refused while one of its programs is running (Windows).
    pub fn remove(&self, id: &str) -> Result<(), String> {
        let editor = self
            .get(id)
            .ok_or_else(|| format!("version {id} is not installed"))?;
        self.delete(&editor.dir)?;
        self.repoint_current()
    }

    /// Renames the folder before deleting it: a program in use makes the rename fail, and nothing is
    /// half removed.
    fn delete(&self, dir: &Path) -> Result<(), String> {
        let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("version");
        let trash = self.dir.join(format!(".removing-{name}"));
        let _ = fs::remove_dir_all(&trash);
        fs::rename(dir, &trash).map_err(|_| format!("{name} is in use: close Veka Editor and try again"))?;
        fs::remove_dir_all(&trash).map_err(|e| format!("{}: {e}", trash.display()))
    }

    /// Points `current` to the newest installed version, or removes it when there is none.
    pub fn repoint_current(&self) -> Result<(), String> {
        let link = self.dir.join(CURRENT);
        remove_link(&link).map_err(|e| format!("{}: {e}", link.display()))?;
        match self.list().first() {
            Some(newest) => make_link(&newest.dir, &link),
            None => Ok(()),
        }
    }
}

fn remove_link(link: &Path) -> std::io::Result<()> {
    if fs::symlink_metadata(link).is_err() {
        return Ok(());
    }
    // A Windows junction is removed as a folder, without touching what it points to.
    if cfg!(windows) {
        fs::remove_dir(link)
    } else {
        fs::remove_file(link)
    }
}

/// A junction on Windows (no administrator rights needed), a symbolic link elsewhere.
#[cfg(windows)]
fn make_link(target: &Path, link: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("mklink: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("mklink: {}", String::from_utf8_lossy(&out.stderr).trim()))
    }
}

#[cfg(not(windows))]
fn make_link(target: &Path, link: &Path) -> Result<(), String> {
    std::os::unix::fs::symlink(target, link).map_err(|e| format!("{}: {e}", link.display()))
}

/// Unpacks a zip into `dest`. A file whose path would leave `dest` refuses the whole archive.
fn unzip(src: &Path, dest: &Path) -> Result<(), String> {
    let err = |e: &dyn std::fmt::Display| format!("{}: {e}", src.display());
    let file = fs::File::open(src).map_err(|e| err(&e))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| err(&e))?;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| err(&e))?;
        let Some(rel) = f.enclosed_name() else {
            return Err(err(&format!("`{}` leaves the archive's folder", f.name())));
        };
        let out = dest.join(rel);
        if f.is_dir() {
            fs::create_dir_all(&out).map_err(|e| err(&e))?;
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| err(&e))?;
        }
        let mut w = fs::File::create(&out).map_err(|e| err(&e))?;
        std::io::copy(&mut f, &mut w).map_err(|e| err(&e))?;
        // The archive records which files are programs (macOS).
        #[cfg(unix)]
        if let Some(mode) = f.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            let mode = (mode & 0o777) | 0o600;
            fs::set_permissions(&out, fs::Permissions::from_mode(mode)).map_err(|e| err(&e))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("veka-install-editors-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// An archive holding the given files.
    fn archive(dir: &Path, name: &str, files: &[&str]) -> PathBuf {
        let path = dir.join(name);
        let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        for f in files {
            zip.start_file(*f, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(f.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        path
    }

    fn exe_in_archive() -> &'static str {
        if cfg!(windows) {
            "VekaEditor.exe"
        } else if cfg!(target_os = "macos") {
            "VekaEditor.app/Contents/MacOS/VekaEditor"
        } else {
            "VekaEditor"
        }
    }

    fn v(id: &str) -> Version {
        Version::from_id(id).unwrap()
    }

    #[test]
    fn versions_side_by_side_newest_first_and_current() {
        let d = tmp("side");
        let store = Store::new(&d);
        let zip = archive(&d, "a.zip", &[exe_in_archive(), "sdk/include/veka.h"]);
        store.install(&zip, v("0.91.0-261220.1"), None).unwrap();
        store.install(&zip, v("0.93.0-261222.3"), None).unwrap();
        store.install(&zip, v("0.92.0-261221.1"), None).unwrap();
        let ids: Vec<String> = store.list().iter().map(Editor::id).collect();
        assert_eq!(ids, ["0.93.0-261222.3", "0.92.0-261221.1", "0.91.0-261220.1"]);
        let current = store.dir().join(CURRENT);
        assert_eq!(
            fs::canonicalize(&current).unwrap(),
            fs::canonicalize(store.dir().join("0.93.0-261222.3")).unwrap()
        );
        store.remove("0.93.0-261222.3").unwrap();
        assert_eq!(
            fs::canonicalize(&current).unwrap(),
            fs::canonicalize(store.dir().join("0.92.0-261221.1")).unwrap()
        );
        assert!(current.join("sdk/include/veka.h").is_file());
        store.remove("0.92.0-261221.1").unwrap();
        store.remove("0.91.0-261220.1").unwrap();
        assert!(store.list().is_empty());
        assert!(fs::symlink_metadata(&current).is_err());
        assert!(store.remove("0.91.0-261220.1").is_err());
    }

    #[test]
    fn a_bad_archive_is_never_listed() {
        let d = tmp("bad");
        let store = Store::new(&d);
        let no_editor = archive(&d, "no.zip", &["readme.txt"]);
        assert!(store.install(&no_editor, v("0.1.0"), None).is_err());
        let escaping = archive(&d, "esc.zip", &[exe_in_archive(), "../out.txt"]);
        assert!(store.install(&escaping, v("0.1.0"), None).is_err());
        let good = archive(&d, "good.zip", &[exe_in_archive()]);
        let wrong = store.install(&good, v("0.1.0"), Some("00"));
        assert!(wrong.unwrap_err().contains("SHA-256"));
        assert!(store.list().is_empty());
        assert!(!d.join("out.txt").exists());
        let left = fs::read_dir(store.dir()).map(|r| r.count()).unwrap_or(0);
        assert_eq!(left, 0, "no staging folder left");
        let sum = sha256_file(&good).unwrap();
        store
            .install(&good, v("0.1.0"), Some(&sum.to_uppercase()))
            .unwrap();
        assert_eq!(store.list().len(), 1);
    }
}
