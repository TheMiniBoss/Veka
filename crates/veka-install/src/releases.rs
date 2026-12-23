//! The repository's GitHub Releases: comparing versions, reading the list, downloading a file and
//! checking its SHA-256 sum against the Release's `SHA256SUMS.txt`.
//!
//! Network access goes through `curl`, shipped with Windows 10+ and macOS: it follows the system
//! settings (certificates, proxy) and adds no TLS library.

use std::path::Path;
use std::process::{Command, Stdio};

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

    /// The name of this version's folder and of its files: `0.1.0-261207.1`, or `0.2.0` for a stable
    /// Release.
    pub fn id(&self) -> String {
        let v = format!("{}.{}.{}", self.major, self.minor, self.fix);
        if self.day > 0 {
            format!("{v}-{:06}.{}", self.day, self.n)
        } else {
            v
        }
    }

    /// The reverse of [`Version::id`].
    pub fn from_id(id: &str) -> Option<Self> {
        match id.split_once('-') {
            Some((v, b)) => Self::parse(v, Some(b)),
            None => Self::parse(id, None),
        }
    }

    /// `v0.1 (261207.1)`, or `v0.2` without a build.
    pub fn display(&self) -> String {
        let version = format!("{}.{}.{}", self.major, self.minor, self.fix);
        if self.day == 0 {
            return veka::version::short(&version);
        }
        veka::version::display_of(&version, Some(&format!("{:06}.{}", self.day, self.n)))
    }
}

/// A Release that has a given kind of file (an installer, an editor archive).
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: Version,
    /// A stable (public) Release, not a pre-release: its build is not shown.
    pub stable: bool,
    pub asset_name: String,
    pub asset_url: String,
    /// The file's size in bytes, 0 when unknown.
    pub asset_size: u64,
    pub sums_url: Option<String>,
    pub tag: String,
    /// The Release's page on GitHub.
    pub page: String,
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
pub fn installer_suffix() -> Option<&'static str> {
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

/// The Releases of a `GET /repos/…/releases` response that have a file ending in `suffix`, newest
/// first. Drafts are left out, and pre-releases too with `stable_only`.
pub fn releases(json: &serde_json::Value, suffix: &str, stable_only: bool) -> Vec<Release> {
    let mut list: Vec<Release> = json
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| !r["draft"].as_bool().unwrap_or(false))
        .filter(|r| !stable_only || !r["prerelease"].as_bool().unwrap_or(false))
        .filter_map(|r| {
            let tag = r["tag_name"].as_str()?;
            let version = release_version(tag, r["name"].as_str().unwrap_or(""))?;
            let assets = r["assets"].as_array()?;
            let find = |pred: &dyn Fn(&str) -> bool| {
                assets.iter().find_map(|a| {
                    let name = a["name"].as_str().filter(|n| pred(n))?;
                    let url = a["browser_download_url"].as_str()?;
                    Some((name.to_string(), url.to_string(), a["size"].as_u64().unwrap_or(0)))
                })
            };
            let (asset_name, asset_url, asset_size) = find(&|n| n.ends_with(suffix))?;
            let sums_url = find(&|n| n == "SHA256SUMS.txt").map(|(_, u, _)| u);
            Some(Release {
                version,
                stable: !r["prerelease"].as_bool().unwrap_or(false),
                asset_name,
                asset_url,
                asset_size,
                sums_url,
                tag: tag.to_string(),
                page: format!("https://github.com/{REPO}/releases/tag/{tag}"),
            })
        })
        .collect();
    list.sort_by_key(|e| std::cmp::Reverse(e.version));
    list
}

/// The newest of [`releases`].
pub fn latest(json: &serde_json::Value, suffix: &str, stable_only: bool) -> Option<Release> {
    releases(json, suffix, stable_only).into_iter().next()
}

/// The newest of [`releases`], if it is newer than `current`.
pub fn newer(
    json: &serde_json::Value,
    suffix: &str,
    current: &Version,
    stable_only: bool,
) -> Option<Release> {
    latest(json, suffix, stable_only).filter(|r| r.version > *current)
}

/// The expected sum of `file` in a `SHA256SUMS.txt` (`<hex>  <name>`).
pub fn expected_sum(sums: &str, file: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let (hash, name) = l.trim().split_once(char::is_whitespace)?;
        (name.trim().trim_start_matches('*') == file).then(|| hash.to_ascii_lowercase())
    })
}

/// The SHA-256 sum of a file, in lowercase hexadecimal.
pub fn sha256_file(path: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let mut file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut hash = Sha256::new();
    std::io::copy(&mut file, &mut hash).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Releases asked for in one request.
const PAGE: usize = 30;

/// The latest Releases of [`REPO`], as GitHub answers them, with the latest stable one.
pub fn fetch() -> Result<serde_json::Value, String> {
    fetch_from(&format!("https://api.github.com/repos/{REPO}/releases"), text)
}

fn fetch_from(url: &str, get: impl Fn(&str) -> Result<String, String>) -> Result<serde_json::Value, String> {
    let read = |url: String| -> Result<serde_json::Value, String> {
        serde_json::from_str(&get(&url)?).map_err(|e| format!("unreadable GitHub response: {e}"))
    };
    let mut json = read(format!("{url}?per_page={PAGE}"))?;
    // Releases are never deleted: test builds can push the stable one off the first page.
    if let Some(list) = json.as_array_mut()
        && list.len() == PAGE
        && list.iter().all(|r| r["prerelease"] == true)
    {
        // Without any stable Release, GitHub answers 404.
        list.extend(read(format!("{url}/latest")).ok());
    }
    Ok(json)
}

/// Downloads the file of `release` to `dest` and checks it against the Release's sums. A file that
/// does not match is removed.
pub fn download(release: &Release, dest: &Path) -> Result<(), String> {
    let sums_url = release
        .sums_url
        .as_deref()
        .ok_or("the Release has no SHA256SUMS.txt")?;
    let expected = expected_sum(&text(sums_url)?, &release.asset_name)
        .ok_or_else(|| format!("{} is not listed in SHA256SUMS.txt", release.asset_name))?;
    file(&release.asset_url, dest)?;
    if sha256_file(dest)? != expected {
        let _ = std::fs::remove_file(dest);
        return Err("the downloaded file is damaged (SHA-256 mismatch)".into());
    }
    Ok(())
}

/// Downloads `url` to the file `dest`, with `curl`.
pub fn get_file(url: &str, dest: &Path) -> Result<(), String> {
    file(url, dest)
}

/// What a version's entry of `Docs/CHANGELOG.md` says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub title: String,
    /// `("Added", [points…])`, in the file's order, Markdown's `**` and backticks removed.
    pub sections: Vec<(String, Vec<String>)>,
}

/// The entry `## X.Y.Z: title` of `version` in the text of a CHANGELOG.
pub fn changelog_entry(text: &str, version: &Version) -> Option<Entry> {
    let heading = format!("## {}.{}.{}:", version.major, version.minor, version.fix);
    let mut lines = text.lines().skip_while(|l| !l.starts_with(&heading));
    let title = lines.next()?[heading.len()..].trim().to_string();
    let mut sections: Vec<(String, Vec<String>)> = Vec::new();
    for line in lines.take_while(|l| !l.starts_with("## ")) {
        let plain = |s: &str| s.trim().replace("**", "").replace('`', "");
        if let Some(kind) = line.strip_prefix("### ") {
            sections.push((kind.trim().to_string(), Vec::new()));
        } else if let Some((_, points)) = sections.last_mut() {
            if let Some(point) = line.strip_prefix("- ") {
                points.push(plain(point));
            } else if !line.trim().is_empty()
                && let Some(last) = points.last_mut()
            {
                // The rest of a point, on the next line.
                last.push(' ');
                last.push_str(&plain(line));
            }
        }
    }
    sections.retain(|(_, points)| !points.is_empty());
    Some(Entry { title, sections })
}

/// The entry of `release` in the CHANGELOG of its tag.
pub fn changelog(release: &Release) -> Result<Entry, String> {
    let url = format!(
        "https://raw.githubusercontent.com/{REPO}/{}/Docs/CHANGELOG.md",
        release.tag
    );
    changelog_entry(&text(&url)?, &release.version).ok_or_else(|| "no notes for this version".into())
}

/// `curl`, without a console window on Windows.
fn curl() -> Command {
    #[cfg(windows)]
    let mut c = {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        let mut c = Command::new(Path::new(&root).join("System32").join("curl.exe"));
        c.creation_flags(CREATE_NO_WINDOW);
        c
    };
    #[cfg(not(windows))]
    let mut c = Command::new("/usr/bin/curl");
    c.args([
        "--fail",
        "--silent",
        "--show-error",
        "--location",
        "--connect-timeout",
        "15",
        "-H",
        "User-Agent: Veka",
    ])
    .stdin(Stdio::null());
    c
}

fn text(url: &str) -> Result<String, String> {
    let out = curl()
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

fn file(url: &str, dest: &Path) -> Result<(), String> {
    let out = curl()
        .args(["--max-time", "1800", "-o"])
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
        assert_eq!(v("0.2.0", None).display(), "v0.2");
        assert!(Version::parse("abc", None).is_none());
    }

    #[test]
    fn a_version_id_reads_back() {
        for id in ["0.93.0-261222.3", "1.0.0", "0.1.0-260105.12"] {
            assert_eq!(Version::from_id(id).unwrap().id(), id);
        }
        assert_eq!(Version::from_id("current"), None);
        assert_eq!(Version::from_id("..\\x"), None);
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
    fn only_a_newer_release_is_an_update() {
        let json = serde_json::json!([
            { "tag_name": "v0.2.0-261208.1", "name": "", "draft": false, "assets": [
                { "name": "VekaSetup-x64.exe", "browser_download_url": "https://x/a.exe" } ] }
        ]);
        let at = |id: &str| Version::from_id(id).unwrap();
        let found = newer(&json, "-x64.exe", &at("0.1.0-261207.1"), false);
        assert_eq!(found.map(|r| r.version), Some(at("0.2.0-261208.1")));
        assert!(newer(&json, "-x64.exe", &at("0.2.0-261208.1"), false).is_none());
        assert!(newer(&json, "-x64.exe", &at("0.3.0-261209.1"), false).is_none());
    }

    #[test]
    fn releases_newest_first_with_their_files() {
        let json = serde_json::json!([
            { "tag_name": "v0.1.0-261207.2", "name": "Veka v0.1 (261207.2)", "draft": false, "assets": [
                { "name": "VekaSetup-0.1.0-261207.2-x64.exe", "browser_download_url": "https://x/2.exe" },
                { "name": "SHA256SUMS.txt", "browser_download_url": "https://x/2.txt" } ] },
            { "tag_name": "v0.1.0-261207.9", "name": "draft", "draft": true, "assets": [
                { "name": "VekaSetup-0.1.0-261207.9-x64.exe", "browser_download_url": "https://x/9.exe" } ] },
            { "tag_name": "v0.1.0-261207.3", "name": "Veka v0.1 (261207.3)", "draft": false, "assets": [
                { "name": "Veka-0.1.0-261207.3-macOS.dmg", "browser_download_url": "https://x/3.dmg" } ] },
            { "tag_name": "v0.1.0-261207.1", "name": "Veka v0.1 (261207.1)", "draft": false, "assets": [
                { "name": "VekaSetup-0.1.0-261207.1-x64.exe", "browser_download_url": "https://x/1.exe", "size": 7 },
                { "name": "VekaEditor-0.1.0-261207.1-windows-x64.zip", "browser_download_url": "https://x/1.zip", "size": 42 } ] }
        ]);
        let w = latest(&json, "-x64.exe", false).unwrap();
        assert_eq!(w.version, v("0.1.0", Some("261207.2")));
        assert_eq!(w.asset_url, "https://x/2.exe");
        assert_eq!(w.sums_url.as_deref(), Some("https://x/2.txt"));
        assert_eq!(w.tag, "v0.1.0-261207.2");
        assert_eq!(
            w.page,
            "https://github.com/TheMiniBoss/Veka/releases/tag/v0.1.0-261207.2"
        );
        let m = latest(&json, "-macOS.dmg", false).unwrap();
        assert_eq!(m.version, v("0.1.0", Some("261207.3")));
        assert!(m.sums_url.is_none());
        let editors = releases(&json, "-windows-x64.zip", false);
        assert_eq!(editors.len(), 1);
        assert_eq!(editors[0].asset_size, 42);
        assert_eq!(releases(&json, "-x64.exe", false).len(), 2);
    }

    #[test]
    fn a_stable_program_only_sees_stable_releases() {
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
    fn the_stable_release_is_found_past_the_first_page() {
        let builds = serde_json::to_string(&vec![serde_json::json!({ "prerelease": true }); PAGE]);
        let builds = builds.unwrap();
        let stable = |url: &str| match url {
            "u/latest" => Ok(r#"{ "tag_name": "v0.2.0", "prerelease": false }"#.to_string()),
            _ => Ok(builds.clone()),
        };
        let list = fetch_from("u", stable).unwrap();
        assert_eq!(list[PAGE]["tag_name"], "v0.2.0");
        // No stable Release yet: GitHub answers 404 and the list stays as it is.
        let none = |url: &str| match url {
            "u/latest" => Err("404".to_string()),
            _ => Ok(builds.clone()),
        };
        let list = fetch_from("u", none).unwrap();
        assert_eq!(list.as_array().map(Vec::len), Some(PAGE));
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

    #[test]
    fn the_changelog_entry_of_a_version() {
        let text = "# Changelog\n\n## 0.95.0: Later\n### Added\n- Not this one.\n\n\
## 0.94.0: French interface\n### Added\n- **View > Language** picks `en` or `fr`,\n  kept between launches.\n\
- A second point.\n\n### Known issues\n- Not tried yet.\n\n## 0.93.0: Before\n### Changed\n- Old.\n";
        let entry = changelog_entry(text, &v("0.94.0", Some("261222.3"))).unwrap();
        assert_eq!(entry.title, "French interface");
        assert_eq!(
            entry.sections,
            [
                (
                    "Added".to_string(),
                    vec![
                        "View > Language picks en or fr, kept between launches.".to_string(),
                        "A second point.".to_string()
                    ]
                ),
                ("Known issues".to_string(), vec!["Not tried yet.".to_string()]),
            ]
        );
        assert!(changelog_entry(text, &v("0.92.0", None)).is_none());
    }
}
