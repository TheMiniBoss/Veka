//! What Veka installs: the editor, the veka command on its own, and the C and C++ SDK
//! (`Docs/VEKA_SDKS.md`). Each [`Part`] keeps its versions side by side, in a folder of
//! [`crate::data_dir`], where `current` points to the newest one, so that `VEKA_SDK` and shortcuts stay
//! put. `bin` of the data folder points to the newest veka command installed, for `PATH`.
//!
//! A version is installed in a staging folder, then renamed: a failed installation is never listed.

use std::fs;
use std::path::{Path, PathBuf};

use crate::releases::{Version, sha256_file};

/// The link to the newest installed version of a part.
pub const CURRENT: &str = "current";

/// The link, in the data folder, to the folder of the newest veka command.
const COMMAND: &str = "bin";

/// Written in the data folder once the SDK of an older editor was looked for.
const SDK_KEPT: &str = "sdk-kept";

/// Something Veka installs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Veka Editor, with the veka command.
    Editor,
    /// The veka command on its own.
    Cli,
    /// The C and C++ SDK.
    Sdk,
}

impl Part {
    /// Every part, in the order Veka shows them.
    pub const ALL: [Part; 3] = [Part::Editor, Part::Cli, Part::Sdk];

    /// Its name for Veka's pages.
    pub fn id(self) -> &'static str {
        match self {
            Part::Editor => "editor",
            Part::Cli => "cli",
            Part::Sdk => "sdk",
        }
    }

    pub fn from_id(id: &str) -> Option<Part> {
        Part::ALL.into_iter().find(|p| p.id() == id)
    }

    /// The folder of its versions, in Veka's data.
    fn folder(self) -> &'static str {
        match self {
            Part::Editor => "Editors",
            Part::Cli => "CLI",
            Part::Sdk => "SDK",
        }
    }

    /// How the name of its archive ends in a Release, on Windows and on macOS. An older Veka takes the first
    /// file that ends like the editor's: the others must end differently.
    pub fn asset_suffixes(self) -> [&'static str; 2] {
        match self {
            Part::Editor => ["-windows-x64.zip", "-macOS.zip"],
            Part::Cli => ["-windows-x64-cli.zip", "-macOS-cli.zip"],
            Part::Sdk => ["-windows-x64-cpp.zip", "-macOS-cpp.zip"],
        }
    }

    /// [`Part::asset_suffixes`] for this system.
    pub fn asset_suffix(self) -> Option<&'static str> {
        let [windows, macos] = self.asset_suffixes();
        if cfg!(windows) {
            Some(windows)
        } else if cfg!(target_os = "macos") {
            Some(macos)
        } else {
            None
        }
    }

    /// The file that the version in `dir` can't do without.
    fn marker(self, dir: &Path) -> PathBuf {
        match self {
            Part::Editor => editor_exe(dir),
            Part::Cli => dir.join("bin").join(command_name()),
            Part::Sdk => dir.join("include/veka.h"),
        }
    }

    /// The folder of the veka command that the version in `dir` holds.
    fn command_dir(self, dir: &Path) -> Option<PathBuf> {
        let bin = match self {
            Part::Editor => editor_resources(dir).join("bin"),
            Part::Cli => dir.join("bin"),
            Part::Sdk => return None,
        };
        bin.join(command_name()).is_file().then_some(bin)
    }
}

fn command_name() -> &'static str {
    if cfg!(windows) { "veka.exe" } else { "veka" }
}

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

/// Where an editor's version keeps its files besides its program.
fn editor_resources(dir: &Path) -> PathBuf {
    if cfg!(target_os = "macos") {
        dir.join("VekaEditor.app/Contents/Resources")
    } else {
        dir.to_path_buf()
    }
}

/// An installed version of a part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub version: Version,
    pub dir: PathBuf,
}

impl Installed {
    pub fn id(&self) -> String {
        self.version.id()
    }

    /// The editor's program, for a version of the editor.
    pub fn exe(&self) -> PathBuf {
        editor_exe(&self.dir)
    }
}

/// The installed versions of one part.
#[derive(Clone, Debug)]
pub struct Store {
    data: PathBuf,
    part: Part,
}

impl Store {
    /// The editors in the data folder `data`.
    pub fn new(data: &Path) -> Self {
        Self::of(data, Part::Editor)
    }

    /// The versions of `part` in the data folder `data`.
    pub fn of(data: &Path, part: Part) -> Self {
        Self {
            data: data.to_path_buf(),
            part,
        }
    }

    pub fn dir(&self) -> PathBuf {
        self.data.join(self.part.folder())
    }

    /// The installed versions, newest first.
    pub fn list(&self) -> Vec<Installed> {
        let mut list: Vec<Installed> = fs::read_dir(self.dir())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let version = Version::from_id(e.file_name().to_str()?)?;
                let dir = e.path();
                self.part
                    .marker(&dir)
                    .is_file()
                    .then_some(Installed { version, dir })
            })
            .collect();
        list.sort_by_key(|e| std::cmp::Reverse(e.version));
        list
    }

    pub fn get(&self, id: &str) -> Option<Installed> {
        self.list().into_iter().find(|e| e.id() == id)
    }

    /// Installs the archive `zip` as `version`, after checking its SHA-256 sum when given. Installing a
    /// version that is already there replaces it.
    pub fn install(&self, zip: &Path, version: Version, sha256: Option<&str>) -> Result<Installed, String> {
        if let Some(expected) = sha256
            && !sha256_file(zip)?.eq_ignore_ascii_case(expected)
        {
            return Err("the downloaded file is damaged (SHA-256 mismatch)".into());
        }
        self.add(version, |staging| unzip(zip, staging))
    }

    /// Adds `version`, whose files `fill` writes into a staging folder.
    fn add(
        &self,
        version: Version,
        fill: impl FnOnce(&Path) -> Result<(), String>,
    ) -> Result<Installed, String> {
        let id = version.id();
        let staging = self.dir().join(format!(".installing-{id}"));
        let _ = fs::remove_dir_all(&staging);
        fs::create_dir_all(&staging).map_err(|e| format!("{}: {e}", staging.display()))?;
        let done = fill(&staging).and_then(|()| {
            if !self.part.marker(&staging).is_file() {
                return Err("the archive doesn't hold what it should".into());
            }
            let dir = self.dir().join(&id);
            if dir.exists() {
                self.delete(&dir)?;
            }
            fs::rename(&staging, &dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            Ok(Installed { version, dir })
        });
        if done.is_err() {
            let _ = fs::remove_dir_all(&staging);
        }
        let installed = done?;
        self.repoint_current()?;
        Ok(installed)
    }

    /// Removes an installed version. Refused while one of its programs is running (Windows).
    pub fn remove(&self, id: &str) -> Result<(), String> {
        let installed = self
            .get(id)
            .ok_or_else(|| format!("version {id} is not installed"))?;
        self.delete(&installed.dir)?;
        self.repoint_current()
    }

    /// Renames the folder before deleting it: a program in use makes the rename fail, and nothing is
    /// half removed.
    fn delete(&self, dir: &Path) -> Result<(), String> {
        let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("version");
        let trash = self.dir().join(format!(".removing-{name}"));
        let _ = fs::remove_dir_all(&trash);
        fs::rename(dir, &trash)
            .map_err(|_| format!("{name} is in use: close the programs that use it and try again"))?;
        fs::remove_dir_all(&trash).map_err(|e| format!("{}: {e}", trash.display()))
    }

    /// Points `current` to the newest installed version, or removes it when there is none; then the
    /// command's link.
    pub fn repoint_current(&self) -> Result<(), String> {
        point(
            &self.dir().join(CURRENT),
            self.list().first().map(|i| i.dir.as_path()),
        )?;
        repoint_command(&self.data)
    }
}

/// Points `bin` of the data folder to the newest veka command installed: the editor's or the one on its
/// own (the editor's on a tie).
pub fn repoint_command(data: &Path) -> Result<(), String> {
    let newest = [Part::Editor, Part::Cli]
        .into_iter()
        .filter_map(|part| {
            Store::of(data, part)
                .list()
                .into_iter()
                .find_map(|i| Some((i.version, part.command_dir(&i.dir)?)))
        })
        .reduce(|best, other| if other.0 > best.0 { other } else { best });
    point(&data.join(COMMAND), newest.as_ref().map(|(_, dir)| dir.as_path()))
}

/// Editors before 0.108 held the SDK: whoever has one keeps it, as the SDK part. Looked for only once, so
/// that an SDK removed on purpose stays removed.
pub fn keep_sdk(data: &Path) -> Result<(), String> {
    let done = data.join(SDK_KEPT);
    if done.exists() {
        return Ok(());
    }
    let sdk = Store::of(data, Part::Sdk);
    if sdk.list().is_empty() {
        let older = Store::new(data).list().into_iter().find_map(|e| {
            let dir = editor_resources(&e.dir).join("sdk");
            Part::Sdk.marker(&dir).is_file().then_some((e.version, dir))
        });
        if let Some((version, from)) = older {
            sdk.add(version, |staging| copy_dir(&from, staging))?;
        }
    }
    fs::create_dir_all(data).map_err(|e| format!("{}: {e}", data.display()))?;
    fs::write(&done, "").map_err(|e| format!("{}: {e}", done.display()))
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    let err = |e: std::io::Error| format!("{}: {e}", from.display());
    fs::create_dir_all(to).map_err(err)?;
    for entry in fs::read_dir(from).map_err(err)? {
        let path = entry.map_err(err)?.path();
        let Some(name) = path.file_name() else { continue };
        if path.is_dir() {
            copy_dir(&path, &to.join(name))?;
        } else {
            fs::copy(&path, to.join(name)).map_err(err)?;
        }
    }
    Ok(())
}

/// Makes `link` a link to `target`, or removes it.
fn point(link: &Path, target: Option<&Path>) -> Result<(), String> {
    remove_link(link).map_err(|e| format!("{}: {e}", link.display()))?;
    match target {
        Some(target) => make_link(target, link),
        None => Ok(()),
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
        let d = std::env::temp_dir().join(format!("veka-install-{name}-{}", std::process::id()));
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
        let ids: Vec<String> = store.list().iter().map(Installed::id).collect();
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

    #[cfg(not(target_os = "macos"))]
    const RESOURCES: &str = "";
    #[cfg(target_os = "macos")]
    const RESOURCES: &str = "VekaEditor.app/Contents/Resources/";

    fn command() -> &'static str {
        if cfg!(windows) { "bin/veka.exe" } else { "bin/veka" }
    }

    /// The veka command `data/bin` runs, as the archive wrote it.
    fn linked_command(d: &Path) -> Option<String> {
        fs::read_to_string(d.join(command())).ok()
    }

    #[test]
    fn each_part_keeps_its_versions_apart() {
        let d = tmp("parts");
        let (cli, sdk) = (Store::of(&d, Part::Cli), Store::of(&d, Part::Sdk));
        let zip = archive(&d, "cli.zip", &[command()]);
        cli.install(&zip, v("0.108.0"), None).unwrap();
        let zip = archive(&d, "sdk.zip", &["include/veka.h"]);
        sdk.install(&zip, v("0.109.0"), None).unwrap();
        assert_eq!(cli.list().len(), 1);
        assert_eq!(sdk.list()[0].id(), "0.109.0");
        assert!(Store::new(&d).list().is_empty());
        // `VEKA_SDK` points here.
        assert!(d.join("SDK/current/include/veka.h").is_file());
        // An archive of another part is refused.
        assert!(cli.install(&zip, v("0.110.0"), None).is_err());
        assert_eq!(cli.list().len(), 1);
    }

    #[test]
    fn the_command_is_the_newest_one_installed() {
        let d = tmp("command");
        let (editor, cli) = (Store::new(&d), Store::of(&d, Part::Cli));
        let in_editor = format!("{RESOURCES}{}", command());
        let zip = archive(&d, "editor.zip", &[exe_in_archive(), &in_editor]);
        editor.install(&zip, v("0.108.0"), None).unwrap();
        assert_eq!(linked_command(&d).as_deref(), Some(in_editor.as_str()));
        let zip = archive(&d, "cli.zip", &[command()]);
        cli.install(&zip, v("0.109.0"), None).unwrap();
        assert_eq!(linked_command(&d).as_deref(), Some(command()));
        // A tie goes to the editor's.
        editor
            .install(
                &archive(&d, "e.zip", &[exe_in_archive(), &in_editor]),
                v("0.109.0"),
                None,
            )
            .unwrap();
        assert_eq!(linked_command(&d).as_deref(), Some(in_editor.as_str()));
        editor.remove("0.109.0").unwrap();
        editor.remove("0.108.0").unwrap();
        assert_eq!(linked_command(&d).as_deref(), Some(command()));
        cli.remove("0.109.0").unwrap();
        assert!(fs::symlink_metadata(d.join("bin")).is_err());
    }

    #[test]
    fn the_sdk_of_an_older_editor_is_kept_once() {
        let d = tmp("keep");
        let header = format!("{RESOURCES}sdk/include/veka.h");
        let zip = archive(&d, "old.zip", &[exe_in_archive(), &header]);
        Store::new(&d).install(&zip, v("0.106.0"), None).unwrap();
        keep_sdk(&d).unwrap();
        let sdk = Store::of(&d, Part::Sdk);
        assert_eq!(sdk.list()[0].id(), "0.106.0");
        assert_eq!(
            fs::read_to_string(d.join("SDK/current/include/veka.h")).unwrap(),
            header
        );
        // Removed on purpose: not copied back.
        sdk.remove("0.106.0").unwrap();
        keep_sdk(&d).unwrap();
        assert!(sdk.list().is_empty());
    }

    #[test]
    fn a_computer_without_an_older_editor_gets_no_sdk() {
        let d = tmp("nokeep");
        keep_sdk(&d).unwrap();
        // An editor installed later never brings one.
        let header = format!("{RESOURCES}sdk/include/veka.h");
        let zip = archive(&d, "old.zip", &[exe_in_archive(), &header]);
        Store::new(&d).install(&zip, v("0.106.0"), None).unwrap();
        keep_sdk(&d).unwrap();
        assert!(Store::of(&d, Part::Sdk).list().is_empty());
    }

    #[test]
    fn an_older_veka_never_takes_another_part_for_the_editor() {
        let [windows, macos] = Part::Editor.asset_suffixes();
        assert_eq!([windows, macos], ["-windows-x64.zip", "-macOS.zip"]);
        for part in [Part::Cli, Part::Sdk] {
            for suffix in part.asset_suffixes() {
                assert!(!suffix.ends_with(windows) && !suffix.ends_with(macos), "{suffix}");
            }
        }
    }
}
