//! La mise à jour de Veka Editor depuis les Releases GitHub du dépôt.
//!
//! - Au lancement (et par `checkForUpdates()`), un fil lit les Releases et retient la plus récente :
//!   version `majeur.mineur.fix`, puis build `AAMMJJ.N` (voir [`veka::version`]).
//! - `installUpdate()` télécharge l'installateur de la plateforme, vérifie sa somme SHA-256
//!   (`SHA256SUMS.txt` de la Release), puis :
//!   - Windows : lance `VekaSetup-….exe` en silencieux (il remplace tout et relance l'éditeur) et quitte ;
//!   - macOS : copie `VekaEditor.app` du `.dmg` à côté de l'app actuelle, quitte, et un petit script
//!     échange les deux puis relance l'éditeur.
//!
//! Le réseau passe par `curl`, livré avec Windows 10+ et macOS : il suit les réglages du système
//! (certificats, proxy) et n'ajoute aucune bibliothèque TLS à l'éditeur.
//!
//! Côté `.vk` :
//!
//! ```text
//! appVersion()        // "v0.1 (261207.1)"
//! updateStatus()      // { etat: "disponible", version: "v0.1 (261207.3)", message: "" }
//! checkForUpdates()   // relance la recherche
//! installUpdate()     // télécharge, installe, relance l'éditeur
//! ```
//!
//! États : `aucun` (rien demandé), `dev` (compilation locale, sans build), `recherche`, `aJour`,
//! `disponible`, `telechargement`, `erreur` (avec `message`).

use std::cmp::Ordering;
use std::path::Path;
#[cfg(any(windows, target_os = "macos"))]
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use veka::lang::{System, Val};

/// Le dépôt dont on lit les Releases.
pub const REPO: &str = "TheMiniBoss/Veka";

/// Une version comparable : `majeur.mineur.fix`, puis le jour et le numéro du build.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub fix: u32,
    /// `AAMMJJ` (0 sans build).
    pub day: u32,
    /// Le numéro du build ce jour-là (0 sans build).
    pub n: u32,
}

impl Version {
    /// `"0.1.0"` et `Some("261207.1")`.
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

    /// La version de ce programme, `None` pour une compilation locale (sans build).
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

/// Une Release qui a un installateur pour cette plateforme.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: Version,
    pub asset_name: String,
    pub asset_url: String,
    pub sums_url: Option<String>,
}

/// Le suffixe de l'installateur de cette plateforme dans une Release.
pub fn asset_suffix() -> Option<&'static str> {
    if cfg!(windows) {
        Some("-x64.exe")
    } else if cfg!(target_os = "macos") {
        Some("-macOS.dmg")
    } else {
        None
    }
}

/// La version d'une Release : le tag `v0.1.0-261207.1`, ou le tag `v0.2.0` et le build entre
/// parenthèses du titre (« Veka v0.2 (261214.1) »).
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

/// La Release la plus récente de la réponse de `GET /repos/…/releases` (brouillons exclus).
pub fn latest(releases: &serde_json::Value, suffix: &str) -> Option<Release> {
    releases
        .as_array()?
        .iter()
        .filter(|r| !r["draft"].as_bool().unwrap_or(false))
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
                asset_name,
                asset_url,
                sums_url,
            })
        })
        .max_by(|a, b| a.version.cmp(&b.version))
}

/// La somme attendue de `file` dans un `SHA256SUMS.txt` (`<hex>  <nom>`).
pub fn expected_sum(sums: &str, file: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let (hash, name) = l.trim().split_once(char::is_whitespace)?;
        (name.trim().trim_start_matches('*') == file).then(|| hash.to_ascii_lowercase())
    })
}

/// Où en est la mise à jour.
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
        let (etat, version, message) = match self {
            Status::Idle => ("aucun", String::new(), String::new()),
            Status::Dev => (
                "dev",
                String::new(),
                "Version de développement : pas de mise à jour.".to_string(),
            ),
            Status::Checking => ("recherche", String::new(), String::new()),
            Status::UpToDate => ("aJour", String::new(), String::new()),
            Status::Available(r) => ("disponible", r.version.display(), String::new()),
            Status::Downloading(r) => ("telechargement", r.version.display(), String::new()),
            Status::Error(m) => ("erreur", String::new(), m.clone()),
        };
        Val::record([
            ("etat", Val::from(etat)),
            ("version", Val::from(version.as_str())),
            ("message", Val::from(message.as_str())),
        ])
    }
}

/// La mise à jour, partagée entre l'interface et le fil qui travaille.
#[derive(Clone)]
pub struct Updater {
    status: Arc<Mutex<Status>>,
    /// Fait ré-évaluer les vues quand l'état change (depuis le fil de travail).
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

    /// Change l'état et fait ré-évaluer les vues (les tests s'en servent pour chaque état).
    pub fn set(&self, s: Status) {
        if let Ok(mut st) = self.status.lock() {
            *st = s;
        }
        (self.refresh)();
    }

    /// Cherche une version plus récente, dans un fil.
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
            me.set(match find_update(current) {
                Ok(Some(r)) => Status::Available(r),
                Ok(None) => Status::UpToDate,
                Err(e) => Status::Error(e),
            });
        });
    }

    /// Télécharge et installe la version disponible, dans un fil ; l'éditeur se ferme puis se relance.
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

fn find_update(current: Version) -> Result<Option<Release>, String> {
    let suffix = asset_suffix().ok_or("pas d'installateur pour cette plateforme")?;
    let url = format!("https://api.github.com/repos/{REPO}/releases?per_page=20");
    let text = curl_text(&url)?;
    let json: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("réponse de GitHub illisible : {e}"))?;
    Ok(latest(&json, suffix).filter(|r| r.version.cmp(&current) == Ordering::Greater))
}

/// `curl`, sans fenêtre de console sur Windows.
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
        .map_err(|e| format!("curl introuvable : {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "pas de réponse de GitHub ({})",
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
        .map_err(|e| format!("curl introuvable : {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "téléchargement impossible ({})",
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
    let dir = std::env::temp_dir().join("VekaUpdate");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let file = dir.join(&release.asset_name);
    curl_file(&release.asset_url, &file)?;
    let sums_url = release
        .sums_url
        .as_deref()
        .ok_or("la Release n'a pas de SHA256SUMS.txt")?;
    let expected = expected_sum(&curl_text(sums_url)?, &release.asset_name)
        .ok_or("l'installateur n'est pas dans SHA256SUMS.txt")?;
    if sha256_file(&file)? != expected {
        return Err("le fichier téléchargé est abîmé (somme SHA-256 différente)".into());
    }
    install(&file, &dir)?;
    std::process::exit(0);
}

/// Windows : l'installateur remplace tout, au même endroit, et relance l'éditeur (`/relaunch=yes`).
#[cfg(windows)]
fn install(setup: &Path, _dir: &Path) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // Installé « pour tous » (Program Files) : l'installateur demandera l'autorisation administrateur.
    let all_users = ["ProgramFiles", "ProgramW6432"]
        .iter()
        .filter_map(std::env::var_os)
        .any(|pf| exe.starts_with(PathBuf::from(pf)));
    Command::new(setup)
        .args(["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/relaunch=yes"])
        .arg(if all_users { "/ALLUSERS" } else { "/CURRENTUSER" })
        .spawn()
        .map_err(|e| format!("installateur : {e}"))?;
    Ok(())
}

/// macOS : la nouvelle app est copiée à côté de l'actuelle ; après la fermeture, un script les échange
/// et relance l'éditeur.
#[cfg(target_os = "macos")]
fn install(dmg: &Path, dir: &Path) -> Result<(), String> {
    let app = current_app()?;
    let mount = dir.join("mnt");
    std::fs::create_dir_all(&mount).map_err(|e| e.to_string())?;
    run(Command::new("/usr/bin/hdiutil")
        .args(["attach", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint"])
        .arg(&mount)
        .arg(dmg))?;
    let parent = app.parent().ok_or("dossier de l'app introuvable")?;
    let new = parent.join(".VekaEditor-update.app");
    let _ = std::fs::remove_dir_all(&new);
    let copied = run(Command::new("/usr/bin/ditto")
        .arg(mount.join("VekaEditor.app"))
        .arg(&new));
    let _ = run(Command::new("/usr/bin/hdiutil")
        .args(["detach", "-quiet"])
        .arg(&mount));
    copied.map_err(|e| format!("copie impossible dans {} : {e}", parent.display()))?;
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
        .map_err(|e| format!("script de mise à jour : {e}"))?;
    Ok(())
}

/// `…/VekaEditor.app`, d'après l'exécutable `…/VekaEditor.app/Contents/MacOS/VekaEditor`.
#[cfg(target_os = "macos")]
fn current_app() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    exe.ancestors()
        .nth(3)
        .filter(|a| a.extension().is_some_and(|e| e == "app"))
        .map(Path::to_path_buf)
        .ok_or_else(|| "l'éditeur ne tourne pas depuis VekaEditor.app".into())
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
    Err("mise à jour impossible sur cette plateforme".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str, b: Option<&str>) -> Version {
        Version::parse(s, b).unwrap()
    }

    #[test]
    fn la_version_puis_le_build() {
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
    fn la_version_d_une_release() {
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
    fn la_plus_recente_avec_un_installateur() {
        let json = serde_json::json!([
            { "tag_name": "v0.1.0-261207.2", "name": "Veka v0.1 (261207.2)", "draft": false, "assets": [
                { "name": "VekaSetup-0.1.0-261207.2-x64.exe", "browser_download_url": "https://x/2.exe" },
                { "name": "SHA256SUMS.txt", "browser_download_url": "https://x/2.txt" } ] },
            { "tag_name": "v0.1.0-261207.9", "name": "brouillon", "draft": true, "assets": [
                { "name": "VekaSetup-0.1.0-261207.9-x64.exe", "browser_download_url": "https://x/9.exe" } ] },
            { "tag_name": "v0.1.0-261207.3", "name": "Veka v0.1 (261207.3)", "draft": false, "assets": [
                { "name": "Veka-0.1.0-261207.3-macOS.dmg", "browser_download_url": "https://x/3.dmg" } ] },
            { "tag_name": "v0.1.0-261207.1", "name": "Veka v0.1 (261207.1)", "draft": false, "assets": [
                { "name": "VekaSetup-0.1.0-261207.1-x64.exe", "browser_download_url": "https://x/1.exe" } ] }
        ]);
        let w = latest(&json, "-x64.exe").unwrap();
        assert_eq!(w.version, v("0.1.0", Some("261207.2")));
        assert_eq!(w.asset_url, "https://x/2.exe");
        assert_eq!(w.sums_url.as_deref(), Some("https://x/2.txt"));
        let m = latest(&json, "-macOS.dmg").unwrap();
        assert_eq!(m.version, v("0.1.0", Some("261207.3")));
        assert!(m.sums_url.is_none());
    }

    #[test]
    fn les_sommes() {
        let sums = "ABCDEF  VekaSetup-0.1.0-261207.2-x64.exe\n123456 *Veka-0.1.0-261207.2-macOS.dmg\n";
        assert_eq!(
            expected_sum(sums, "VekaSetup-0.1.0-261207.2-x64.exe").as_deref(),
            Some("abcdef")
        );
        assert_eq!(
            expected_sum(sums, "Veka-0.1.0-261207.2-macOS.dmg").as_deref(),
            Some("123456")
        );
        assert_eq!(expected_sum(sums, "autre"), None);
    }
}
