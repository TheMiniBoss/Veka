//! The extensions of a profile on the disk: Veka copies each one in `<data>/Web/<profile>/Extensions/<id>`, with
//! a list of them beside (`extensions.json`). The engine loads them from there at every launch.

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use veka_ui::web::WebExtension;

const MANIFEST: &str = "manifest.json";
const LIST: &str = "extensions.json";

/// An extension Veka keeps.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Record {
    /// The name of its folder.
    pub id: String,
    pub name: String,
    pub version: String,
    pub enabled: bool,
    /// The id the engine gave it.
    pub engine: Option<String>,
    /// The path of its settings page.
    pub settings: Option<String>,
    /// Why the engine refused it.
    pub error: Option<String>,
}

impl Record {
    /// As the views see it. `scheme`: how the engine opens its pages (`chrome-extension`), if it does.
    pub fn shown(&self, scheme: Option<&str>) -> WebExtension {
        let settings_url = match (scheme, &self.engine, &self.settings) {
            (Some(s), Some(id), Some(page)) => Some(format!("{s}://{id}/{}", page.trim_start_matches('/'))),
            _ => None,
        };
        WebExtension {
            id: self.id.clone(),
            name: self.name.clone(),
            version: self.version.clone(),
            enabled: self.enabled,
            settings_url,
            error: self.error.clone(),
        }
    }
}

/// The extensions of one profile.
#[derive(Clone, Debug)]
pub(crate) struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn folder(&self, id: &str) -> PathBuf {
        self.dir.join(id)
    }

    /// Those whose folder is still there.
    pub fn load(&self) -> Vec<Record> {
        let text = fs::read_to_string(self.dir.join(LIST)).unwrap_or_default();
        let list: Value = serde_json::from_str(&text).unwrap_or_default();
        let list = list.as_array().cloned().unwrap_or_default();
        list.iter()
            .filter_map(|v| {
                let id = v["id"].as_str().filter(|id| is_folder_name(id))?;
                let mut r = read(&self.folder(id), id).ok()?;
                r.enabled = v["enabled"].as_bool().unwrap_or(true);
                r.engine = v["engine"].as_str().map(str::to_owned);
                Some(r)
            })
            .collect()
    }

    pub fn save(&self, records: &[Record]) -> Result<(), String> {
        let list: Vec<Value> = records
            .iter()
            .map(|r| json!({ "id": r.id, "enabled": r.enabled, "engine": r.engine }))
            .collect();
        let text = serde_json::to_string_pretty(&list).unwrap_or_default();
        // Written beside, then put in place: a crash leaves the old list.
        let (new, list) = (self.dir.join("extensions.new"), self.dir.join(LIST));
        fs::create_dir_all(&self.dir)
            .and_then(|()| fs::write(&new, text))
            .and_then(|()| fs::rename(&new, &list))
            .map_err(|e| e.to_string())
    }

    /// Copies the extension at `src`: a folder, its `manifest.json`, or an archive (`.zip`, `.crx`, `.xpi`).
    /// The one of the same name is replaced. Slow: not on the main thread.
    pub fn install(&self, src: &Path) -> Result<Record, String> {
        let staging = self.dir.join(format!(".new-{}", std::process::id()));
        let _ = fs::remove_dir_all(&staging);
        let done = self.install_in(src, &staging);
        let _ = fs::remove_dir_all(&staging);
        done.map_err(|e| {
            let name = src.file_name().unwrap_or(src.as_os_str()).to_string_lossy();
            format!("{name}: {e}")
        })
    }

    fn install_in(&self, src: &Path, staging: &Path) -> Result<Record, String> {
        fs::create_dir_all(staging).map_err(|e| e.to_string())?;
        if src.is_dir() {
            copy(&root(src)?, staging)?;
        } else if src.file_name().is_some_and(|n| n == MANIFEST) {
            copy(src.parent().unwrap_or(src), staging)?;
        } else {
            unzip(&fs::read(src).map_err(|e| e.to_string())?, staging)?;
        }
        let new = root(staging)?;
        // The signatures of a store: the engines refuse them in a folder.
        let _ = fs::remove_dir_all(new.join("_metadata"));
        let id = folder_name(&read(&new, "")?.name);
        let record = read(&new, &id)?;
        let (place, old) = (self.folder(&id), self.dir.join(format!(".old-{id}")));
        let _ = fs::remove_dir_all(&old);
        if place.exists() {
            fs::rename(&place, &old).map_err(|e| e.to_string())?;
        }
        if let Err(e) = fs::rename(&new, &place) {
            let _ = fs::rename(&old, &place);
            return Err(e.to_string());
        }
        let _ = fs::remove_dir_all(&old);
        Ok(record)
    }

    pub fn delete(&self, id: &str) {
        if is_folder_name(id) {
            let _ = fs::remove_dir_all(self.folder(id));
        }
    }
}

/// What the manifest in `dir` says.
fn read(dir: &Path, id: &str) -> Result<Record, String> {
    let text = fs::read_to_string(dir.join(MANIFEST)).map_err(|e| format!("{MANIFEST}: {e}"))?;
    let m: Value =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("{MANIFEST}: {e}"))?;
    let name = m["name"].as_str().ok_or("its manifest has no name")?;
    let text = |v: &Value| v.as_str().filter(|s| !s.is_empty()).map(str::to_owned);
    Ok(Record {
        id: id.to_owned(),
        name: message(dir, &m, name),
        version: text(&m["version"]).unwrap_or_default(),
        enabled: true,
        engine: None,
        settings: text(&m["options_ui"]["page"]).or_else(|| text(&m["options_page"])),
        error: None,
    })
}

/// `__MSG_name__` in a manifest is a text of `_locales`.
fn message(dir: &Path, manifest: &Value, text: &str) -> String {
    let Some(key) = text.strip_prefix("__MSG_").and_then(|t| t.strip_suffix("__")) else {
        return text.to_owned();
    };
    let locale = manifest["default_locale"]
        .as_str()
        .filter(|l| is_folder_name(l))
        .unwrap_or("en");
    let found = fs::read_to_string(dir.join("_locales").join(locale).join("messages.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok())
        .and_then(|m| {
            let (_, v) = m.as_object()?.iter().find(|(k, _)| k.eq_ignore_ascii_case(key))?;
            v["message"].as_str().map(str::to_owned)
        });
    found.unwrap_or_else(|| key.to_owned())
}

/// The folder of the manifest: `dir`, or the only one in it.
fn root(dir: &Path) -> Result<PathBuf, String> {
    if dir.join(MANIFEST).is_file() {
        return Ok(dir.to_owned());
    }
    let inside: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.join(MANIFEST).is_file())
        .collect();
    match <[PathBuf; 1]>::try_from(inside) {
        Ok([one]) => Ok(one),
        Err(_) => Err(format!("no {MANIFEST}: not a browser extension")),
    }
}

fn copy(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(from).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        // `.git` and the like are not the extension's; a link could lead anywhere.
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        if entry.file_name().to_string_lossy().starts_with('.') || kind.is_symlink() {
            continue;
        }
        let place = to.join(entry.file_name());
        if kind.is_dir() {
            copy(&entry.path(), &place)?;
        } else {
            fs::copy(entry.path(), &place).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// A `.crx` is a zip after a header that signs it.
fn zip_of(bytes: &[u8]) -> Option<&[u8]> {
    let Some(rest) = bytes.strip_prefix(b"Cr24") else {
        return Some(bytes);
    };
    let word = |at: usize| Some(u32::from_le_bytes(rest.get(at..at + 4)?.try_into().ok()?) as usize);
    let start = match word(0)? {
        2 => word(4)?.checked_add(word(8)?)?.checked_add(12)?,
        _ => word(4)?.checked_add(8)?,
    };
    rest.get(start..)
}

fn unzip(bytes: &[u8], dest: &Path) -> Result<(), String> {
    let bytes = zip_of(bytes).ok_or("the file is cut short")?;
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        let Some(name) = f.enclosed_name() else {
            return Err(format!("`{}` leaves the folder of the extension", f.name()));
        };
        let out = dest.join(name);
        if f.is_dir() {
            fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut w = fs::File::create(&out).map_err(|e| e.to_string())?;
        std::io::copy(&mut f, &mut w).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// A name that is one folder for every system, and for the profiles of WebView2: letters, digits, `-`, `_`, and
/// `~` with its number for the rest. Two names never give the same one, unless only their case differs.
pub(crate) fn folder_name(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_' => out.push(c),
            ' ' => out.push('+'),
            _ => out.push_str(&format!("~{:x}~", c as u32)),
        }
        // The longest WebView2 takes is 64.
        if out.len() > 52 {
            out.truncate(50);
            let sum = name.bytes().fold(0xcbf29ce484222325u64, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
            });
            out.push_str(&format!("-{:08x}", sum as u32));
            break;
        }
    }
    if out.is_empty() { "~".to_owned() } else { out }
}

fn is_folder_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_+~".contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    struct Temp(PathBuf);
    impl Temp {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("veka-ext-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Temp(dir)
        }
        fn write(&self, path: &str, text: &str) {
            let path = self.0.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const BLOCKER: &str = r#"{"manifest_version":3,"name":"__MSG_extName__","version":"1.2","default_locale":"en","options_ui":{"page":"/dashboard.html"}}"#;

    fn archive(files: &[(&str, &str)]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, text) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn a_folder_is_copied_listed_and_read_again() {
        let t = Temp::new("folder");
        t.write("src/manifest.json", BLOCKER);
        t.write(
            "src/_locales/en/messages.json",
            r#"{"extname":{"message":"Blocker Lite"}}"#,
        );
        t.write("src/js/a.js", "1");
        t.write("src/.git/config", "");
        let store = Store::new(t.0.join("Extensions"));
        // By its folder, or by its manifest.
        store.install(&t.0.join("src")).unwrap();
        let mut r = store.install(&t.0.join("src/manifest.json")).unwrap();
        assert_eq!(
            (r.id.as_str(), r.name.as_str(), r.version.as_str()),
            ("Blocker+Lite", "Blocker Lite", "1.2")
        );
        assert!(store.folder(&r.id).join("js/a.js").is_file());
        assert!(!store.folder(&r.id).join(".git").exists());
        assert_eq!(r.shown(Some("chrome-extension")).settings_url, None);
        (r.enabled, r.engine) = (false, Some("abc".into()));
        store.save(std::slice::from_ref(&r)).unwrap();
        assert_eq!(store.load(), [r.clone()]);
        let url = r.shown(Some("chrome-extension")).settings_url;
        assert_eq!(url.as_deref(), Some("chrome-extension://abc/dashboard.html"));
        store.delete(&r.id);
        assert!(store.load().is_empty());
    }

    #[test]
    fn archives_are_opened_even_signed_or_in_a_folder() {
        let t = Temp::new("zip");
        let store = Store::new(t.0.join("Extensions"));
        let zip = archive(&[
            ("ext/manifest.json", r#"{"name":"Ad/Block","version":"2"}"#),
            ("ext/_metadata/verified_contents.json", "x"),
        ]);
        let mut crx = b"Cr24\x03\0\0\0\x05\0\0\0hello".to_vec();
        crx.extend(&zip);
        for (name, bytes) in [("a.zip", &zip), ("a.crx", &crx)] {
            fs::write(t.0.join(name), bytes).unwrap();
            let r = store.install(&t.0.join(name)).unwrap();
            assert_eq!(r.id, "Ad~2f~Block");
            assert!(!store.folder(&r.id).join("_metadata").exists());
        }
    }

    #[test]
    fn what_is_not_an_extension_is_refused_and_leaves_nothing() {
        let t = Temp::new("bad");
        let store = Store::new(t.0.join("Extensions"));
        fs::write(t.0.join("a.zip"), archive(&[("readme.txt", "hi")])).unwrap();
        fs::write(
            t.0.join("b.zip"),
            archive(&[("../evil.txt", "hi"), (MANIFEST, BLOCKER)]),
        )
        .unwrap();
        fs::write(t.0.join("c.crx"), b"Cr24\x03\0\0\0\xff\xff\xff\xff").unwrap();
        let why = store.install(&t.0.join("a.zip")).unwrap_err();
        assert!(why.starts_with("a.zip: no manifest.json"), "{why}");
        assert!(store.install(&t.0.join("b.zip")).is_err());
        assert!(store.install(&t.0.join("c.crx")).is_err());
        assert!(!t.0.join("Extensions/evil.txt").exists() && !t.0.join("evil.txt").exists());
        assert_eq!(fs::read_dir(t.0.join("Extensions")).unwrap().count(), 0);
    }

    #[test]
    fn folder_names_are_short_and_safe() {
        assert_eq!(folder_name("Work"), "Work");
        assert_eq!(folder_name("../é"), "~2e~~2e~~2f~~e9~");
        let (a, b) = (folder_name(&"a".repeat(99)), folder_name(&"a".repeat(98)));
        assert!(a.len() <= 64 && a != b);
        for n in ["", "..", "é", "a b"] {
            assert!(is_folder_name(&folder_name(n)), "{n}");
        }
    }
}
