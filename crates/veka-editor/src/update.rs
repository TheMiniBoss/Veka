//! Veka Editor updates, from the repository's GitHub Releases.
//!
//! - At launch (and on `checkForUpdates()`), a thread reads the Releases and keeps the newest one:
//!   `major.minor.fix` version, then `YYMMDD.N` build (see [`veka::version`]). A stable editor only
//!   looks at stable Releases; a test build looks at all of them (`Docs/VERSIONING.md`).
//! - `installUpdate()` downloads the platform's installer, checks its SHA-256 sum (the Release's
//!   `SHA256SUMS.txt`), then:
//!   - Windows: runs `VekaSetup-….exe` silently (it replaces everything and reopens the editor) and quits;
//!   - macOS: copies `VekaEditor.app` from the `.dmg` next to the current app, quits, and a small script
//!     swaps the two and reopens the editor.
//!
//! Network access goes through `curl`, shipped with Windows 10+ and macOS: it follows the system
//! settings (certificates, proxy) and adds no TLS library to the editor.
//!
//! In `.vk`:
//!
//! ```text
//! appVersion()        // "v0.1 (261207.1)"
//! updateStatus()      // { state: "available", version: "v0.1 (261207.3)", message: "" }
//! checkForUpdates()   // checks again
//! installUpdate()     // downloads, installs, reopens the editor
//! ```
//!
//! States: `none` (nothing asked yet), `dev` (local build, no build number), `checking`, `upToDate`,
//! `available`, `downloading`, `error` (with `message`), `managed` (Veka, the hub, installed this editor and
//! updates it: nothing is looked for, and `checkForUpdates()` opens Veka).

use std::cmp::Ordering;
use std::path::Path;
#[cfg(any(windows, target_os = "macos"))]
use std::path::PathBuf;
#[cfg(any(windows, target_os = "macos"))]
use std::process::Command;
#[cfg(target_os = "macos")]
use std::process::Stdio;
use std::sync::{Arc, Mutex};

use veka::lang::{System, Val};

use veka_install::releases;
pub use veka_install::releases::{
    REPO, Release, Version, expected_sum, installer_suffix as asset_suffix, latest, release_version,
};

/// Where the update stands.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Idle,
    Dev,
    Checking,
    UpToDate,
    Available(Release),
    Downloading(Release),
    Error(String),
    Managed,
}

impl Status {
    fn to_val(&self) -> Val {
        let (state, version, message) = match self {
            Status::Idle => ("none", String::new(), String::new()),
            Status::Dev => ("dev", String::new(), "Development build: no updates.".to_string()),
            Status::Checking => ("checking", String::new(), String::new()),
            Status::UpToDate => ("upToDate", String::new(), String::new()),
            Status::Available(r) => ("available", r.display(), String::new()),
            Status::Downloading(r) => ("downloading", r.display(), String::new()),
            Status::Error(m) => ("error", String::new(), m.clone()),
            Status::Managed => ("managed", String::new(), String::new()),
        };
        Val::record([
            ("state", Val::from(state)),
            ("version", Val::from(version.as_str())),
            ("message", Val::from(message.as_str())),
        ])
    }
}

/// The update, shared between the interface and the worker thread.
#[derive(Clone)]
pub struct Updater {
    status: Arc<Mutex<Status>>,
    /// Re-evaluates the views when the state changes (from the worker thread).
    refresh: Arc<dyn Fn() + Send + Sync>,
    /// Opens Veka, when it installed this editor.
    hub: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl Updater {
    pub fn new(refresh: impl Fn() + Send + Sync + 'static) -> Self {
        let status = if Version::current().is_some() {
            Status::Idle
        } else {
            Status::Dev
        };
        Self {
            status: Arc::new(Mutex::new(status)),
            refresh: Arc::new(refresh),
            hub: None,
        }
    }

    /// Veka installed this editor and updates it: "Check for Updates" calls `open`.
    pub fn with_hub(mut self, open: impl Fn() + Send + Sync + 'static) -> Self {
        self.hub = Some(Arc::new(open));
        self.set(Status::Managed);
        self
    }

    pub fn status(&self) -> Status {
        self.status.lock().map(|s| s.clone()).unwrap_or(Status::Idle)
    }

    /// Sets the state and re-evaluates the views (tests use it for each state).
    pub fn set(&self, s: Status) {
        if let Ok(mut st) = self.status.lock() {
            *st = s;
        }
        (self.refresh)();
    }

    /// Looks for a newer version, on a thread.
    pub fn check(&self) {
        if self.hub.is_some() {
            return;
        }
        let Some(current) = Version::current() else {
            return self.set(Status::Dev);
        };
        if matches!(self.status(), Status::Checking | Status::Downloading(_)) {
            return;
        }
        self.set(Status::Checking);
        let me = self.clone();
        std::thread::spawn(move || {
            // The previous update's installer (about 80 MB) is no longer needed. Best effort: on
            // Windows the installer may still be finishing for a moment.
            let _ = std::fs::remove_dir_all(download_dir());
            me.set(match find_update(current) {
                Ok(Some(r)) => Status::Available(r),
                Ok(None) => Status::UpToDate,
                Err(e) => Status::Error(e),
            });
        });
    }

    /// Downloads and installs the available version, on a thread; the editor quits and reopens.
    pub fn install(&self) {
        let Status::Available(release) = self.status() else {
            return;
        };
        self.set(Status::Downloading(release.clone()));
        let me = self.clone();
        std::thread::spawn(move || {
            if let Err(e) = download_and_install(&release) {
                me.set(Status::Error(e));
            }
        });
    }
}

impl System for Updater {
    fn call(&self, name: &str, _args: &[Val]) -> Option<Result<Val, String>> {
        Some(Ok(match name {
            "appVersion" => Val::from(veka::version::display().as_str()),
            "updateStatus" => self.status().to_val(),
            "checkForUpdates" => {
                match &self.hub {
                    Some(open) => open(),
                    None => self.check(),
                }
                Val::Bool(true)
            }
            "installUpdate" => {
                self.install();
                Val::Bool(true)
            }
            _ => return None,
        }))
    }
}

/// Where the installer is downloaded. Emptied at the next launch (the update is done by then).
fn download_dir() -> std::path::PathBuf {
    std::env::temp_dir().join("VekaUpdate")
}

fn find_update(current: Version) -> Result<Option<Release>, String> {
    let suffix = asset_suffix().ok_or("no installer for this platform")?;
    let json = releases::fetch()?;
    Ok(latest(&json, suffix, veka::version::is_stable())
        .filter(|r| r.version.cmp(&current) == Ordering::Greater))
}

fn download_and_install(release: &Release) -> Result<(), String> {
    let dir = download_dir();
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let file = dir.join(&release.asset_name);
    releases::download(release, &file)?;
    install(&file, &dir)?;
    std::process::exit(0);
}

/// Windows: the installer replaces everything, in the same place, and reopens the editor (`/relaunch=yes`).
#[cfg(windows)]
fn install(setup: &Path, _dir: &Path) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // Installed for all users (Program Files): the installer will ask for administrator rights.
    let all_users = ["ProgramFiles", "ProgramW6432"]
        .iter()
        .filter_map(std::env::var_os)
        .any(|pf| exe.starts_with(PathBuf::from(pf)));
    Command::new(setup)
        .args(["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/relaunch=yes"])
        .arg(if all_users { "/ALLUSERS" } else { "/CURRENTUSER" })
        .spawn()
        .map_err(|e| format!("installer: {e}"))?;
    Ok(())
}

/// macOS: the new app is copied next to the current one; after quitting, a script swaps them and
/// reopens the editor.
#[cfg(target_os = "macos")]
fn install(dmg: &Path, dir: &Path) -> Result<(), String> {
    let app = current_app()?;
    let mount = dir.join("mnt");
    std::fs::create_dir_all(&mount).map_err(|e| e.to_string())?;
    run(Command::new("/usr/bin/hdiutil")
        .args(["attach", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint"])
        .arg(&mount)
        .arg(dmg))?;
    let parent = app.parent().ok_or("app folder not found")?;
    let new = parent.join(".VekaEditor-update.app");
    let _ = std::fs::remove_dir_all(&new);
    let copied = run(Command::new("/usr/bin/ditto")
        .arg(mount.join("VekaEditor.app"))
        .arg(&new));
    let _ = run(Command::new("/usr/bin/hdiutil")
        .args(["detach", "-quiet"])
        .arg(&mount));
    copied.map_err(|e| format!("cannot copy into {}: {e}", parent.display()))?;
    let old = parent.join(".VekaEditor-old.app");
    let script = r#"while kill -0 "$1" 2>/dev/null; do sleep 0.2; done
rm -rf "$4"
mv "$2" "$4" && mv "$3" "$2" && rm -rf "$4"
open "$2""#;
    Command::new("/bin/sh")
        .args(["-c", script, "veka-update"])
        .arg(std::process::id().to_string())
        .arg(&app)
        .arg(&new)
        .arg(&old)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("update script: {e}"))?;
    Ok(())
}

/// `…/VekaEditor.app`, from the executable `…/VekaEditor.app/Contents/MacOS/VekaEditor`.
#[cfg(target_os = "macos")]
fn current_app() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    exe.ancestors()
        .nth(3)
        .filter(|a| a.extension().is_some_and(|e| e == "app"))
        .map(Path::to_path_buf)
        .ok_or_else(|| "the editor is not running from VekaEditor.app".into())
}

#[cfg(target_os = "macos")]
fn run(cmd: &mut Command) -> Result<(), String> {
    let out = cmd.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn install(_file: &Path, _dir: &Path) -> Result<(), String> {
    Err("updates are not supported on this platform".into())
}
