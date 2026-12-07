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
//! `available`, `downloading`, `error` (with `message`).

use std::cmp::Ordering;
use std::path::Path;
#[cfg(any(windows, target_os = "macos"))]
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use veka::lang::{System, Val};

/// The repository whose Releases are read.
pub const REPO: &str = "TheMiniBoss/Veka";

/// A comparable version: `major.minor.fix`, then the build's day and number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub fix: u32,
    /// `YYMMDD` (0 without a build).
    pub day: u32,
    /// The build's number on that day (0 without a build).
    pub n: u32,
}

impl Version {
    /// `"0.1.0"` and `Some("261207.1")`.
    pub fn parse(version: &str, build: Option<&str>) -> Option<Self> {
        let mut v = version.trim().trim_start_matches('v').split('.');
        let major = v.next()?.parse().ok()?;
        let minor = v.next().unwrap_or("0").parse().ok()?;
        let fix = v.next().unwrap_or("0").parse().ok()?;
        if v.next().is_some() {
            return None;
        }
        let (day, n) = match build {
            Some(b) => {
                let (d, n) = b.trim().split_once('.')?;
                (d.parse().ok()?, n.parse().ok()?)
            }
            None => (0, 0),
        };
        Some(Self {
            major,
            minor,
            fix,
            day,
            n,
        })
    }

    /// This program's version, `None` for a local build (no build number).
    pub fn current() -> Option<Self> {
        Self::parse(veka::version::VERSION, Some(veka::version::build()?))
    }

    /// `v0.1 (261207.1)`.
    pub fn display(&self) -> String {
        let build = (self.day > 0).then(|| format!("{:06}.{}", self.day, self.n));
        veka::version::display_of(
            &format!("{}.{}.{}", self.major, self.minor, self.fix),
            build.as_deref(),
        )
    }
}

/// A Release that has an installer for this platform.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: Version,
    /// A stable (public) Release, not a pre-release: its build is not shown.
    pub stable: bool,
    pub asset_name: String,
    pub asset_url: String,
    pub sums_url: Option<String>,
}

impl Release {
    /// `v0.2` for a stable Release, `v0.2 (261208.3)` for a test build.
    pub fn display(&self) -> String {
        if self.stable {
            veka::version::short(&format!(
                "{}.{}.{}",
                self.version.major, self.version.minor, self.version.fix
            ))
        } else {
            self.version.display()
        }
    }
}

/// The suffix of this platform's installer in a Release.
pub fn asset_suffix() -> Option<&'static str> {
    if cfg!(windows) {
        Some("-x64.exe")
    } else if cfg!(target_os = "macos") {
        Some("-macOS.dmg")
    } else {
        None
    }
}

/// A Release's version: the tag `v0.1.0-261207.1`, or the tag `v0.2.0` and the build in parentheses
/// in the title ("Veka v0.2 (261214.1)").
pub fn release_version(tag: &str, name: &str) -> Option<Version> {
    let tag = tag.trim_start_matches('v');
    let (version, build) = match tag.split_once('-') {
        Some((v, b)) => (v, Some(b.to_string())),
        None => {
            let b = name
                .rsplit_once('(')
                .and_then(|(_, rest)| rest.split_once(')'))
                .map(|(b, _)| b.to_string());
            (tag, b)
        }
    };
    Version::parse(version, build.as_deref())
}

/// The newest Release in a `GET /repos/…/releases` response (drafts excluded; pre-releases too with
/// `stable_only`).
pub fn latest(releases: &serde_json::Value, suffix: &str, stable_only: bool) -> Option<Release> {
    releases
        .as_array()?
        .iter()
        .filter(|r| !r["draft"].as_bool().unwrap_or(false))
        .filter(|r| !stable_only || !r["prerelease"].as_bool().unwrap_or(false))
        .filter_map(|r| {
            let version = release_version(r["tag_name"].as_str()?, r["name"].as_str().unwrap_or(""))?;
            let assets = r["assets"].as_array()?;
            let url_of = |pred: &dyn Fn(&str) -> bool| {
                assets.iter().find_map(|a| {
                    let name = a["name"].as_str().filter(|n| pred(n))?;
                    let url = a["browser_download_url"].as_str()?;
                    Some((name.to_string(), url.to_string()))
                })
            };
            let (asset_name, asset_url) = url_of(&|n| n.ends_with(suffix))?;
            let sums_url = url_of(&|n| n == "SHA256SUMS.txt").map(|(_, u)| u);
            Some(Release {
                version,
                stable: !r["prerelease"].as_bool().unwrap_or(false),
                asset_name,
                asset_url,
                sums_url,
            })
        })
        .max_by(|a, b| a.version.cmp(&b.version))
}

/// The expected sum of `file` in a `SHA256SUMS.txt` (`<hex>  <name>`).
pub fn expected_sum(sums: &str, file: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let (hash, name) = l.trim().split_once(char::is_whitespace)?;
        (name.trim().trim_start_matches('*') == file).then(|| hash.to_ascii_lowercase())
    })
}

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
        }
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
                self.check();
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
    let url = format!("https://api.github.com/repos/{REPO}/releases?per_page=20");
    let text = curl_text(&url)?;
    let json: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("unreadable GitHub response: {e}"))?;
    Ok(latest(&json, suffix, veka::version::is_stable())
        .filter(|r| r.version.cmp(&current) == Ordering::Greater))
}

/// `curl`, without a console window on Windows.
fn curl() -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        let mut c = Command::new(Path::new(&root).join("System32").join("curl.exe"));
        c.creation_flags(CREATE_NO_WINDOW);
        c
    }
    #[cfg(not(windows))]
    Command::new("/usr/bin/curl")
}

fn curl_args(c: &mut Command) -> &mut Command {
    c.args([
        "--fail",
        "--silent",
        "--show-error",
        "--location",
        "--connect-timeout",
        "15",
        "-H",
        "User-Agent: VekaEditor",
    ])
    .stdin(Stdio::null())
}

fn curl_text(url: &str) -> Result<String, String> {
    let out = curl_args(&mut curl())
        .args([
            "--max-time",
            "30",
            "-H",
            "Accept: application/vnd.github+json",
            url,
        ])
        .output()
        .map_err(|e| format!("curl not found: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "no response from GitHub ({})",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    String::from_utf8(out.stdout).map_err(|e| e.to_string())
}

fn curl_file(url: &str, dest: &Path) -> Result<(), String> {
    let out = curl_args(&mut curl())
        .args(["--max-time", "900", "-o"])
        .arg(dest)
        .arg(url)
        .output()
        .map_err(|e| format!("curl not found: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "download failed ({})",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

fn sha256_file(path: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    Ok(Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

fn download_and_install(release: &Release) -> Result<(), String> {
    let dir = download_dir();
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let file = dir.join(&release.asset_name);
    curl_file(&release.asset_url, &file)?;
    let sums_url = release
        .sums_url
        .as_deref()
        .ok_or("the Release has no SHA256SUMS.txt")?;
    let expected = expected_sum(&curl_text(sums_url)?, &release.asset_name)
        .ok_or("the installer is not listed in SHA256SUMS.txt")?;
    if sha256_file(&file)? != expected {
        return Err("the downloaded file is damaged (SHA-256 mismatch)".into());
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str, b: Option<&str>) -> Version {
        Version::parse(s, b).unwrap()
    }

    #[test]
    fn version_then_build() {
        assert!(v("0.1.0", Some("261207.2")) > v("0.1.0", Some("261207.1")));
        assert!(v("0.1.0", Some("261208.1")) > v("0.1.0", Some("261207.9")));
        assert!(v("0.1.0", Some("261207.10")) > v("0.1.0", Some("261207.9")));
        assert!(v("0.2.0", Some("261201.1")) > v("0.1.5", Some("261231.4")));
        assert!(v("1.0.0", None) > v("0.9.9", Some("261231.4")));
        assert_eq!(v("0.1.0", Some("261207.1")).display(), "v0.1 (261207.1)");
        assert_eq!(v("1.0.2", Some("260801.2")).display(), "v1.0.2 (260801.2)");
        assert!(Version::parse("abc", None).is_none());
    }

    #[test]
    fn release_version_from_tag_and_title() {
        assert_eq!(
            release_version("v0.1.0-261207.3", "Veka v0.1 (261207.3)"),
            Some(v("0.1.0", Some("261207.3")))
        );
        assert_eq!(
            release_version("v0.2.0", "Veka v0.2 (261214.1)"),
            Some(v("0.2.0", Some("261214.1")))
        );
        assert_eq!(release_version("v0.2.0", "Veka"), Some(v("0.2.0", None)));
    }

    #[test]
    fn newest_release_with_an_installer() {
        let json = serde_json::json!([
            { "tag_name": "v0.1.0-261207.2", "name": "Veka v0.1 (261207.2)", "draft": false, "assets": [
                { "name": "VekaSetup-0.1.0-261207.2-x64.exe", "browser_download_url": "https://x/2.exe" },
                { "name": "SHA256SUMS.txt", "browser_download_url": "https://x/2.txt" } ] },
            { "tag_name": "v0.1.0-261207.9", "name": "draft", "draft": true, "assets": [
                { "name": "VekaSetup-0.1.0-261207.9-x64.exe", "browser_download_url": "https://x/9.exe" } ] },
            { "tag_name": "v0.1.0-261207.3", "name": "Veka v0.1 (261207.3)", "draft": false, "assets": [
                { "name": "Veka-0.1.0-261207.3-macOS.dmg", "browser_download_url": "https://x/3.dmg" } ] },
            { "tag_name": "v0.1.0-261207.1", "name": "Veka v0.1 (261207.1)", "draft": false, "assets": [
                { "name": "VekaSetup-0.1.0-261207.1-x64.exe", "browser_download_url": "https://x/1.exe" } ] }
        ]);
        let w = latest(&json, "-x64.exe", false).unwrap();
        assert_eq!(w.version, v("0.1.0", Some("261207.2")));
        assert_eq!(w.asset_url, "https://x/2.exe");
        assert_eq!(w.sums_url.as_deref(), Some("https://x/2.txt"));
        let m = latest(&json, "-macOS.dmg", false).unwrap();
        assert_eq!(m.version, v("0.1.0", Some("261207.3")));
        assert!(m.sums_url.is_none());
    }

    #[test]
    fn a_stable_editor_only_sees_stable_releases() {
        let json = serde_json::json!([
            { "tag_name": "v0.3.0-261210.1", "name": "Veka v0.3 (261210.1)", "prerelease": true, "assets": [
                { "name": "VekaSetup-0.3.0-261210.1-x64.exe", "browser_download_url": "https://x/b.exe" } ] },
            { "tag_name": "v0.2.0", "name": "Veka v0.2", "prerelease": false, "assets": [
                { "name": "VekaSetup-0.2.0-x64.exe", "browser_download_url": "https://x/s.exe" } ] }
        ]);
        let beta = latest(&json, "-x64.exe", false).unwrap();
        assert_eq!(beta.display(), "v0.3 (261210.1)");
        let stable = latest(&json, "-x64.exe", true).unwrap();
        assert!(stable.stable);
        assert_eq!(stable.display(), "v0.2");
        // Same code as a test build of 0.2.0: not offered to it.
        assert!(stable.version < v("0.2.0", Some("261208.3")));
        assert!(stable.version > v("0.1.0", Some("261207.9")));
    }

    #[test]
    fn checksums() {
        let sums = "ABCDEF  VekaSetup-0.1.0-261207.2-x64.exe\n123456 *Veka-0.1.0-261207.2-macOS.dmg\n";
        assert_eq!(
            expected_sum(sums, "VekaSetup-0.1.0-261207.2-x64.exe").as_deref(),
            Some("abcdef")
        );
        assert_eq!(
            expected_sum(sums, "Veka-0.1.0-261207.2-macOS.dmg").as_deref(),
            Some("123456")
        );
        assert_eq!(expected_sum(sums, "other"), None);
    }
}
