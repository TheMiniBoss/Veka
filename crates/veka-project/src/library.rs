//! Where add-ons are found, which ones a project activates, and `import "@author/name"`.
//!
//! Three places, the first one wins:
//!
//! 1. the project: `MyApp/Addons/<author>/<name>/` (shared with the project, in git);
//! 2. the user's library: `%LOCALAPPDATA%\Veka\Library\Addons\<author>\<name>\<version>\` (Windows),
//!    `~/Library/Application Support/Veka/Library/Addons/…` (macOS), `$XDG_DATA_HOME/veka/library/Addons/…`
//!    (Linux), or `$VEKA_LIBRARY/Addons/…` when that variable is set;
//! 3. the add-ons shipped with Veka: `addons/` next to the executable (`Contents/Resources/Addons` in a macOS
//!    bundle).
//!
//! In each place an add-on is `<author>/<name>/addon.vk`, or one folder per version:
//! `<author>/<name>/<version>/addon.vk`.
//!
//! Installing is not enough: a project activates what it uses in its manifest (`addons: [{ id, version }]`).
//! `veka.lock`, next to the manifest, keeps the exact version and the sha256 of each one.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use veka_lang::ast::ExprKind;
use veka_lang::parse_expr;

use crate::addon::{ADDON_MANIFEST, AddonManifest, Dependency, Permission, inside, valid_id};
use crate::manifest::string;
use crate::semver::Version;

/// The folder of a project's own add-ons.
pub const ADDONS_DIR: &str = "Addons";
/// The lock file, next to the project's manifest.
pub const LOCK_FILE: &str = "veka.lock";

/// Where an installed add-on comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    Project,
    User,
    Bundled,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Project => "project",
            Source::User => "library",
            Source::Bundled => "veka",
        }
    }
}

/// An add-on found on disk.
#[derive(Clone, Debug, PartialEq)]
pub struct Installed {
    pub manifest: AddonManifest,
    pub dir: PathBuf,
    pub source: Source,
}

impl Installed {
    /// The sha256 of the package: every file, sorted by path (hex).
    pub fn sha256(&self) -> String {
        package_sha256(&self.dir)
    }
}

/// The add-ons a project uses, resolved: one version of each, the requested ones and what they need.
#[derive(Clone, Debug, Default)]
pub struct Resolved {
    pub addons: Vec<Installed>,
    /// Things to know that do not stop the project (a copy that differs from `veka.lock`).
    pub warnings: Vec<String>,
}

impl Resolved {
    pub fn get(&self, id: &str) -> Option<&Installed> {
        self.addons.iter().find(|a| a.manifest.id == id)
    }

    /// The entries of `veka.lock` for these add-ons.
    pub fn locked(&self) -> Vec<Locked> {
        self.addons
            .iter()
            .map(|a| Locked {
                id: a.manifest.id.clone(),
                version: a.manifest.version,
                sha256: a.sha256(),
            })
            .collect()
    }
}

/// An entry of `veka.lock`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Locked {
    pub id: String,
    pub version: Version,
    pub sha256: String,
}

/// The places where add-ons are looked for, the first one first.
#[derive(Clone, Debug, Default)]
pub struct Library {
    places: Vec<(Source, PathBuf)>,
}

impl Library {
    /// The project's `Addons/`, the user's library, the add-ons shipped with Veka.
    pub fn for_project(root: &Path) -> Self {
        let mut places = vec![(Source::Project, root.join(ADDONS_DIR))];
        if let Some(d) = user_dir() {
            places.push((Source::User, d.join(ADDONS_DIR)));
        }
        if let Some(d) = bundled_dir() {
            places.push((Source::Bundled, d));
        }
        Self { places }
    }

    /// Exactly these places (tests, tools).
    pub fn with_places(places: Vec<(Source, PathBuf)>) -> Self {
        Self { places }
    }

    pub fn places(&self) -> &[(Source, PathBuf)] {
        &self.places
    }

    /// Every add-on of every place (a manifest that cannot be read is skipped).
    pub fn all(&self) -> Vec<Installed> {
        package_dirs(&self.places, ADDON_MANIFEST)
            .into_iter()
            .filter_map(|(source, dir)| {
                Some(Installed {
                    manifest: read_manifest(&dir)?,
                    dir,
                    source,
                })
            })
            .collect()
    }

    /// The installed versions of `id`, in the order of the places, the newest first in each.
    pub fn versions(&self, id: &str) -> Vec<Installed> {
        let mut v: Vec<Installed> = self.all().into_iter().filter(|a| a.manifest.id == id).collect();
        v.sort_by(|a, b| {
            a.source
                .cmp(&b.source)
                .then(b.manifest.version.cmp(&a.manifest.version))
        });
        v
    }

    /// Resolves what a project asks for: each add-on of `wanted` and those they need, one version of each.
    /// The project's own copy wins, then the version of `lock`, then the newest. `plugins` are the
    /// plugins the project activates (an add-on that needs another one is refused). Errors are sentences.
    pub fn resolve(
        &self,
        wanted: &[Dependency],
        plugins: &[Dependency],
        lock: &[Locked],
    ) -> Result<Resolved, Vec<String>> {
        let mut out = Resolved::default();
        let mut errors = Vec::new();
        // (dependency, who asks for it)
        let mut todo: Vec<(Dependency, String)> = wanted
            .iter()
            .map(|d| (d.clone(), "the project".to_string()))
            .collect();
        let mut asked: BTreeMap<String, Vec<(Dependency, String)>> = BTreeMap::new();
        let veka = Version::veka();
        while !todo.is_empty() {
            let (dep, by) = todo.remove(0);
            asked
                .entry(dep.id.clone())
                .or_default()
                .push((dep.clone(), by.clone()));
            if let Some(chosen) = out.get(&dep.id) {
                if !dep.version.matches(chosen.manifest.version) {
                    let first = &asked[&dep.id][0];
                    errors.push(format!(
                        "add-on `{}`: {} asks for {} and {} for {}; only one version can be used in a project",
                        dep.id, first.1, first.0.version, by, dep.version
                    ));
                }
                continue;
            }
            let candidates = self.versions(&dep.id);
            if candidates.is_empty() {
                errors.push(format!(
                    "add-on `{}` ({} asks for it) is not installed",
                    dep.id, by
                ));
                continue;
            }
            let fits = |a: &&Installed| {
                dep.version.matches(a.manifest.version) && a.manifest.veka.is_none_or(|r| r.matches(veka))
            };
            let locked = lock.iter().find(|l| l.id == dep.id);
            let pick = candidates
                .iter()
                .filter(|a| a.source == Source::Project)
                .find(fits)
                .or_else(|| {
                    locked.and_then(|l| {
                        candidates
                            .iter()
                            .filter(fits)
                            .find(|a| a.manifest.version == l.version)
                    })
                })
                .or_else(|| {
                    candidates
                        .iter()
                        .filter(fits)
                        .max_by_key(|a| (a.manifest.version, std::cmp::Reverse(a.source)))
                });
            let Some(pick) = pick else {
                let found: Vec<String> = candidates
                    .iter()
                    .map(|a| a.manifest.version.to_string())
                    .collect();
                let too_new = candidates
                    .iter()
                    .filter(|a| dep.version.matches(a.manifest.version))
                    .find_map(|a| a.manifest.veka.filter(|r| !r.matches(veka)));
                errors.push(match too_new {
                    Some(r) => format!(
                        "add-on `{}` needs Veka {r} (this is Veka {veka}); update the add-on or Veka",
                        dep.id
                    ),
                    None => format!(
                        "add-on `{}`: {by} asks for {} but the installed versions are {}",
                        dep.id,
                        dep.version,
                        found.join(", ")
                    ),
                });
                continue;
            };
            if let Some(l) = locked
                && l.version == pick.manifest.version
                && l.sha256 != pick.sha256()
            {
                out.warnings.push(format!(
                    "add-on `{}` {}: the installed files differ from {LOCK_FILE}",
                    dep.id, l.version
                ));
            }
            for p in &pick.manifest.plugins {
                match plugins.iter().find(|q| q.id == p.id) {
                    None => errors.push(format!(
                        "add-on `{}` needs the plugin `{}` ({}); activate it in the project (`plugins`)",
                        dep.id, p.id, p.version
                    )),
                    Some(q) if q.version != p.version && !compatible(&q.version, &p.version) => {
                        errors.push(format!(
                            "add-on `{}` needs the plugin `{}` {} but the project activates {}",
                            dep.id, p.id, p.version, q.version
                        ));
                    }
                    Some(_) => {}
                }
            }
            let name = format!("add-on `{}`", dep.id);
            todo.extend(pick.manifest.addons.iter().map(|d| (d.clone(), name.clone())));
            out.addons.push(pick.clone());
        }
        if errors.is_empty() { Ok(out) } else { Err(errors) }
    }
}

/// The folders of the packages of `places` (each `<author>/<name>/` or `<author>/<name>/<version>/`
/// holding `manifest`), in the order of the places.
pub(crate) fn package_dirs(places: &[(Source, PathBuf)], manifest: &str) -> Vec<(Source, PathBuf)> {
    let mut out = Vec::new();
    for (source, base) in places {
        let Ok(authors) = fs::read_dir(base) else {
            continue;
        };
        let mut authors: Vec<PathBuf> = authors.filter_map(Result::ok).map(|e| e.path()).collect();
        authors.sort();
        for a in authors.into_iter().filter(|p| p.is_dir()) {
            let Ok(names) = fs::read_dir(&a) else {
                continue;
            };
            let mut names: Vec<PathBuf> = names.filter_map(Result::ok).map(|e| e.path()).collect();
            names.sort();
            for dir in names.into_iter().filter(|p| p.is_dir()) {
                if dir.join(manifest).is_file() {
                    out.push((*source, dir));
                } else if let Ok(versions) = fs::read_dir(&dir) {
                    let mut v: Vec<PathBuf> = versions
                        .filter_map(Result::ok)
                        .map(|e| e.path())
                        .filter(|p| p.join(manifest).is_file())
                        .collect();
                    v.sort();
                    out.extend(v.into_iter().map(|d| (*source, d)));
                }
            }
        }
    }
    out
}

/// Two requests that some version satisfies (their base versions, at least).
pub(crate) fn compatible(a: &crate::semver::VersionReq, b: &crate::semver::VersionReq) -> bool {
    use crate::semver::VersionReq::{Compatible, Exact};
    let base = |r: &crate::semver::VersionReq| match *r {
        Compatible(v) | Exact(v) => v,
    };
    a.matches(base(b)) || b.matches(base(a))
}

fn read_manifest(dir: &Path) -> Option<AddonManifest> {
    AddonManifest::parse(&fs::read_to_string(dir.join(ADDON_MANIFEST)).ok()?).ok()
}

/// The user's library: `$VEKA_LIBRARY`, or the system's place for application data.
pub fn user_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("VEKA_LIBRARY").filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(d));
    }
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        env("LOCALAPPDATA").map(|d| d.join("Veka").join("Library"))
    } else if cfg!(target_vendor = "apple") {
        env("HOME").map(|h| h.join("Library/Application Support/Veka/Library"))
    } else {
        env("XDG_DATA_HOME")
            .or_else(|| env("HOME").map(|h| h.join(".local/share")))
            .map(|d| d.join("veka/library"))
    }
}

/// The add-ons shipped with Veka, next to the running executable.
pub fn bundled_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    if dir.ends_with("Contents/MacOS") {
        return Some(dir.parent()?.join("Resources/Addons"));
    }
    Some(dir.join("addons"))
}

/// The sha256 of one file (hex).
pub fn file_sha256(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut h = Sha256::new();
    std::io::copy(&mut file, &mut h).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// The sha256 of a folder: each file's path (with `/`) and bytes, sorted by path.
pub fn package_sha256(dir: &Path) -> String {
    let mut files = Vec::new();
    collect(dir, dir, &mut files);
    files.sort();
    let mut h = Sha256::new();
    for rel in files {
        h.update(rel.as_bytes());
        h.update([0]);
        let bytes = fs::read(dir.join(&rel)).unwrap_or_default();
        h.update((bytes.len() as u64).to_le_bytes());
        h.update(&bytes);
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn collect(dir: &Path, root: &Path, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for e in entries.filter_map(Result::ok) {
        let p = e.path();
        if p.is_dir() {
            collect(&p, root, out);
        } else if let Ok(rel) = p.strip_prefix(root) {
            out.push(
                rel.components()
                    .map(|c| c.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/"),
            );
        }
    }
}

/// Reads the add-ons of `veka.lock` (an empty list when there is none or it cannot be read).
pub fn read_lock(path: &Path) -> Vec<Locked> {
    read_lock_section(path, "addons")
}

/// Reads a list of `veka.lock`: `"addons"` or `"plugins"` (a renamed plugin with its current id).
pub fn read_lock_section(path: &Path, section: &str) -> Vec<Locked> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(e) = parse_expr(&text) else {
        return Vec::new();
    };
    let ExprKind::Record(fields) = &e.kind else {
        return Vec::new();
    };
    let Some((_, list)) = fields.iter().find(|(k, _)| k == section) else {
        return Vec::new();
    };
    let ExprKind::Array(items) = &list.kind else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|it| {
            let ExprKind::Record(f) = &it.kind else {
                return None;
            };
            let get = |n: &str| f.iter().find(|(k, _)| k == n).and_then(|(_, v)| string(v));
            let id = get("id")?;
            Some(Locked {
                id: match section {
                    "plugins" => crate::renamed::current_id(&id).to_string(),
                    _ => id,
                },
                version: Version::parse(&get("version")?)?,
                sha256: get("sha256").unwrap_or_default(),
            })
        })
        .collect()
}

/// The text of `veka.lock` for these add-ons (and no plugin).
pub fn lock_source(resolved: &Resolved) -> String {
    lock_text(&resolved.locked(), &[])
}

/// The text of `veka.lock`: the exact add-ons and plugins of a project.
pub fn lock_text(addons: &[Locked], plugins: &[Locked]) -> String {
    let mut s = String::from(
        "// Written by Veka: the exact add-ons and plugins of this project. Keep it in git.\n{\n",
    );
    for (name, list) in [("addons", addons), ("plugins", plugins)] {
        if list.is_empty() && name == "plugins" {
            continue;
        }
        let mut list: Vec<&Locked> = list.iter().collect();
        list.sort_by(|a, b| a.id.cmp(&b.id));
        s += &format!("    {name}: [\n");
        for l in list {
            s += &format!(
                "        {{ id: \"{}\", version: \"{}\", sha256: \"{}\" }},\n",
                l.id, l.version, l.sha256
            );
        }
        s += "    ],\n";
    }
    s + "}\n"
}

/// Reads the files of `import "…"`: relative to `dir`, or `@author/name[/path]` in the resolved add-ons.
///
/// An add-on file that calls a system function its manifest does not allow (`permissions`) is refused.
#[derive(Clone, Debug)]
pub struct AddonLoader {
    dir: PathBuf,
    resolved: Result<Resolved, Vec<String>>,
    library: Library,
}

impl AddonLoader {
    /// `dir`: the folder relative imports start from. `resolved`: the project's add-ons, or why they
    /// could not be resolved (given back by every `@` import).
    pub fn new(dir: PathBuf, resolved: Result<Resolved, Vec<String>>, library: Library) -> Self {
        Self {
            dir,
            resolved,
            library,
        }
    }

    /// Without project: relative imports only.
    pub fn plain(dir: PathBuf) -> Self {
        Self::new(dir, Ok(Resolved::default()), Library::default())
    }

    pub fn resolved(&self) -> Result<&Resolved, &[String]> {
        self.resolved.as_ref().map_err(Vec::as_slice)
    }

    /// The file an import names: relative to the folder, or inside an activated add-on.
    pub fn file(&self, path: &str) -> Result<PathBuf, String> {
        self.locate(path).map(|(p, _)| p)
    }

    fn locate(&self, path: &str) -> Result<Located<'_>, String> {
        let Some(rest) = path.strip_prefix('@') else {
            return Ok((self.dir.join(path), None));
        };
        let mut parts = rest.splitn(3, '/');
        let id = format!("{}/{}", parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        let file = parts.next();
        if !valid_id(&id) {
            return Err(format!("`@{id}`: an add-on is imported as `@author/name`"));
        }
        let resolved = self.resolved.as_ref().map_err(|e| e.join("\n"))?;
        let Some(addon) = resolved.get(&id) else {
            return Err(if self.library.versions(&id).is_empty() {
                format!("add-on `{id}` is not installed")
            } else {
                format!(
                    "add-on `{id}` is installed but not activated in this project: add {{ id: \"{id}\", version: \"…\" }} to `addons` in the project's manifest"
                )
            });
        };
        let rel = file.unwrap_or(&addon.manifest.entry);
        if !inside(rel) {
            return Err(format!("`@{id}/{rel}`: the path must stay inside the add-on"));
        }
        let full = rel.split('/').fold(addon.dir.clone(), |p, s| p.join(s));
        Ok((full, Some((&addon.manifest, rel.to_string()))))
    }

    pub fn load(&self, path: &str) -> Result<String, String> {
        let (full, addon) = self.locate(path)?;
        let text = fs::read_to_string(&full).map_err(|e| match &addon {
            Some((m, rel)) => format!("add-on `{}`, {rel}: {e}", m.id),
            None => e.to_string(),
        })?;
        if let Some((m, rel)) = addon {
            check_permissions(m, &rel, &text)?;
        }
        Ok(text)
    }
}

/// A file to import, and the add-on it belongs to with its path inside it.
type Located<'a> = (PathBuf, Option<(&'a AddonManifest, String)>);

/// Refuses an add-on file that calls a system function its manifest does not allow.
pub fn check_permissions(manifest: &AddonManifest, file: &str, source: &str) -> Result<(), String> {
    let (module, _) = veka_lang::parse(source);
    let mut missing: Vec<(String, Permission)> = Vec::new();
    for (name, _) in veka_lang::called_functions(module) {
        if let Some(p) = Permission::of_function(&name)
            && !manifest.permissions.contains(&p)
            && !missing.iter().any(|(n, _)| *n == name)
        {
            missing.push((name, p));
        }
    }
    if missing.is_empty() {
        return Ok(());
    }
    let list: Vec<String> = missing
        .iter()
        .map(|(n, p)| format!("`{n}` (permission \"{}\")", p.name()))
        .collect();
    Err(format!(
        "add-on `{}`, {file}: calls {} without declaring it in `permissions`",
        manifest.id,
        list.join(", ")
    ))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::semver::VersionReq;

    pub(crate) fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("veka-addons-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    pub(crate) fn addon(dir: &Path, id: &str, version: &str, extra: &str, source: &str) {
        fs::create_dir_all(dir.join("Sources")).unwrap();
        fs::write(
            dir.join(ADDON_MANIFEST),
            format!(
                "{{ id: \"{id}\", name: \"{id}\", version: \"{version}\", entry: \"Sources/Main.vk\", {extra} }}"
            ),
        )
        .unwrap();
        fs::write(dir.join("Sources/Main.vk"), source).unwrap();
    }

    fn dep(id: &str, v: &str) -> Dependency {
        Dependency {
            id: id.into(),
            version: VersionReq::parse(v).unwrap(),
        }
    }

    #[test]
    fn find_and_resolve() {
        let d = tmp("resolve");
        let user = d.join("user");
        addon(&user.join("a/fire/1.0.0"), "a/fire", "1.0.0", "", "view Fire {}");
        addon(
            &user.join("a/fire/1.3.0"),
            "a/fire",
            "1.3.0",
            "addons: [{ id: \"a/spark\", version: \"^2.0\" }]",
            "view Fire {}",
        );
        addon(&user.join("a/fire/2.0.0"), "a/fire", "2.0.0", "", "view Fire {}");
        addon(
            &user.join("a/spark/2.1.0"),
            "a/spark",
            "2.1.0",
            "",
            "view Spark {}",
        );
        addon(
            &user.join("a/spark/1.0.0"),
            "a/spark",
            "1.0.0",
            "",
            "view Spark {}",
        );
        let lib = Library::with_places(vec![(Source::User, user.clone())]);
        assert_eq!(lib.all().len(), 5);

        // The newest compatible version, and what it needs.
        let r = lib.resolve(&[dep("a/fire", "^1.0")], &[], &[]).unwrap();
        assert_eq!(r.get("a/fire").unwrap().manifest.version, Version::new(1, 3, 0));
        assert_eq!(r.get("a/spark").unwrap().manifest.version, Version::new(2, 1, 0));

        // veka.lock keeps an older version.
        let lock = vec![Locked {
            id: "a/fire".into(),
            version: Version::new(1, 0, 0),
            sha256: "x".into(),
        }];
        let r = lib.resolve(&[dep("a/fire", "^1.0")], &[], &lock).unwrap();
        assert_eq!(r.get("a/fire").unwrap().manifest.version, Version::new(1, 0, 0));
        assert_eq!(r.warnings.len(), 1, "{:?}", r.warnings);

        // The project's own copy wins.
        let project = d.join("project");
        addon(&project.join("a/fire"), "a/fire", "1.1.0", "", "view Fire {}");
        let lib2 = Library::with_places(vec![(Source::Project, project), (Source::User, user)]);
        let r = lib2.resolve(&[dep("a/fire", "^1.0")], &[], &[]).unwrap();
        assert_eq!(r.get("a/fire").unwrap().source, Source::Project);

        // Errors: missing, no version that fits, two requests that conflict.
        let e = lib.resolve(&[dep("a/none", "^1")], &[], &[]).unwrap_err();
        assert!(e[0].contains("not installed"), "{e:?}");
        let e = lib.resolve(&[dep("a/fire", "^3")], &[], &[]).unwrap_err();
        assert!(e[0].contains("1.0.0"), "{e:?}");
        let e = lib
            .resolve(&[dep("a/fire", "^1.3"), dep("a/spark", "^1")], &[], &[])
            .unwrap_err();
        assert!(e.iter().any(|m| m.contains("only one version")), "{e:?}");
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn plugins_and_veka_versions() {
        let d = tmp("plugins");
        addon(
            &d.join("a/sfml"),
            "a/sfml",
            "1.0.0",
            "plugins: [{ id: \"veka/sfml\", version: \"^1.0\" }]",
            "view S {}",
        );
        addon(
            &d.join("a/future"),
            "a/future",
            "1.0.0",
            "veka: \"^99.0\"",
            "view F {}",
        );
        let lib = Library::with_places(vec![(Source::User, d.clone())]);
        let e = lib.resolve(&[dep("a/sfml", "^1")], &[], &[]).unwrap_err();
        assert!(e[0].contains("plugin `veka/sfml`"), "{e:?}");
        assert!(
            lib.resolve(&[dep("a/sfml", "^1")], &[dep("veka/sfml", "^1.0")], &[])
                .is_ok()
        );
        let e = lib.resolve(&[dep("a/future", "^1")], &[], &[]).unwrap_err();
        assert!(e[0].contains("needs Veka ^99.0.0"), "{e:?}");
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn lock_roundtrip_and_sha() {
        let d = tmp("lock");
        addon(&d.join("a/b"), "a/b", "1.2.0", "", "view B {}");
        let lib = Library::with_places(vec![(Source::User, d.clone())]);
        let r = lib.resolve(&[dep("a/b", "^1")], &[], &[]).unwrap();
        let sha = r.addons[0].sha256();
        assert_eq!(sha.len(), 64);
        let lock = d.join(LOCK_FILE);
        fs::write(&lock, lock_source(&r)).unwrap();
        assert_eq!(
            read_lock(&lock),
            [Locked {
                id: "a/b".into(),
                version: Version::new(1, 2, 0),
                sha256: sha.clone()
            }]
        );
        fs::write(d.join("a/b/Sources/Main.vk"), "view B { Text(\"changed\") }").unwrap();
        assert_ne!(package_sha256(&d.join("a/b")), sha);
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn loader_and_permissions() {
        let d = tmp("loader");
        let lib_dir = d.join("lib");
        addon(
            &lib_dir.join("a/files"),
            "a/files",
            "1.0.0",
            "",
            "func f() { readFile(\"x\") }",
        );
        addon(
            &lib_dir.join("a/allowed"),
            "a/allowed",
            "1.0.0",
            "permissions: [\"files\"]",
            "func f() { readFile(\"x\") }",
        );
        addon(&lib_dir.join("a/other"), "a/other", "1.0.0", "", "view O {}");
        fs::write(lib_dir.join("a/other/Sources/More.vk"), "view More {}").unwrap();
        let lib = Library::with_places(vec![(Source::User, lib_dir)]);
        let r = lib.resolve(&[dep("a/files", "^1"), dep("a/allowed", "^1")], &[], &[]);
        let loader = AddonLoader::new(d.clone(), r, lib.clone());
        fs::write(d.join("local.vk"), "view L {}").unwrap();
        assert_eq!(loader.load("local.vk").unwrap(), "view L {}");
        assert!(loader.load("@a/allowed").unwrap().contains("readFile"));
        let e = loader.load("@a/files").unwrap_err();
        assert!(e.contains("`readFile` (permission \"files\")"), "{e}");
        let e = loader.load("@a/other").unwrap_err();
        assert!(e.contains("not activated"), "{e}");
        assert!(loader.load("@a/missing").unwrap_err().contains("not installed"));
        assert!(loader.load("@a/allowed/../../x").is_err());
        assert!(loader.load("@nope").is_err());

        let r = lib.resolve(&[dep("a/other", "^1")], &[], &[]);
        let loader = AddonLoader::new(d.clone(), r, lib);
        assert_eq!(loader.load("@a/other/Sources/More.vk").unwrap(), "view More {}");
        let _ = fs::remove_dir_all(d);
    }
}
