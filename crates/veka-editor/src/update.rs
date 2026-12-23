//! Veka Editor updates, from the repository's GitHub Releases.
//!
//! - At launch (and on `checkForUpdates()`), a thread reads the Releases and keeps the newest one:
//!   `major.minor.fix` version, then `YYMMDD.N` build (see [`veka::version`]). A stable editor only
//!   looks at stable Releases; a test build looks at all of them (`Docs/VERSIONING.md`).
//! - `installUpdate()` downloads the platform's installer, checks its SHA-256 sum (the Release's
//!   `SHA256SUMS.txt`), then installs it and quits ([`veka_install::update`]): the installer installs
//!   Veka, the hub, which takes over the editor. Editors that Veka installed don't update themselves.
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
//! installUpdate()     // downloads, installs, opens Veka
//! ```
//!
//! States: `none` (nothing asked yet), `dev` (local build, no build number), `checking`, `upToDate`,
//! `available`, `downloading`, `error` (with `message`), `managed` (Veka, the hub, installed this editor and
//! updates it: nothing is looked for, and `checkForUpdates()` opens Veka).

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
    Ok(releases::newer(
        &json,
        suffix,
        &current,
        veka::version::is_stable(),
    ))
}

fn download_and_install(release: &Release) -> Result<(), String> {
    let dir = download_dir();
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let file = dir.join(&release.asset_name);
    releases::download(release, &file)?;
    veka_install::update::apply(&file, &dir)?;
    std::process::exit(0);
}
