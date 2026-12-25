//! The editor's Library: the add-ons and plugins a project can see, installing a package (a folder or a
//! `.vkaddon` / `.vkplugin` zip), removing one, and activating it in the project.

use std::fs;
use std::path::{Path, PathBuf};

use crate::addon::{ADDON_MANIFEST, AddonManifest, Dependency, valid_id};
use crate::category::Category;
use crate::library::{ADDONS_DIR, Library, Source, package_sha256};
use crate::plugin::{PLUGIN_MANIFEST, PLUGINS_DIR, PluginLibrary, PluginManifest};
use crate::project::Project;
use crate::semver::{Version, VersionReq};

/// An add-on or a plugin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackageKind {
    Addon,
    Plugin,
}

impl PackageKind {
    pub fn name(self) -> &'static str {
        match self {
            PackageKind::Addon => "addon",
            PackageKind::Plugin => "plugin",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        match s {
            "addon" => Some(PackageKind::Addon),
            "plugin" => Some(PackageKind::Plugin),
            _ => None,
        }
    }

    fn dir(self) -> &'static str {
        match self {
            PackageKind::Addon => ADDONS_DIR,
            PackageKind::Plugin => PLUGINS_DIR,
        }
    }
}

/// What the Library shows of a package.
#[derive(Clone, Debug, PartialEq)]
pub struct Package {
    pub kind: PackageKind,
    pub id: String,
    pub name: String,
    pub version: Version,
    pub description: String,
    pub author: String,
    pub license: String,
    pub category: Category,
    pub dir: PathBuf,
    pub source: Source,
    /// `Preview.png` of the package, if it has one.
    pub preview: Option<PathBuf>,
    /// An add-on's permissions (`files`, `dialogs`…).
    pub permissions: Vec<String>,
    /// What it needs: `veka/sfml ^1.0`.
    pub needs: Vec<Dependency>,
    /// A plugin: `runtime`, `editor` or `host`.
    pub plugin_kind: Option<String>,
}

impl Package {
    fn of_addon(m: AddonManifest, dir: PathBuf, source: Source) -> Self {
        Self {
            kind: PackageKind::Addon,
            preview: preview(&dir),
            permissions: m.permissions.iter().map(|p| p.name().to_string()).collect(),
            needs: m.addons.iter().chain(&m.plugins).cloned().collect(),
            id: m.id,
            name: m.name,
            version: m.version,
            description: m.description,
            author: m.author,
            license: m.license,
            category: m.category,
            dir,
            source,
            plugin_kind: None,
        }
    }

    fn of_plugin(m: PluginManifest, dir: PathBuf, source: Source) -> Self {
        Self {
            kind: PackageKind::Plugin,
            preview: preview(&dir),
            permissions: Vec::new(),
            needs: m.plugins.clone(),
            plugin_kind: Some(m.kind.name().to_string()),
            id: m.id,
            name: m.name,
            version: m.version,
            description: m.description,
            author: m.author,
            license: m.license,
            category: m.category,
            dir,
            source,
        }
    }

    /// Reads the package of a folder (its `addon.vk` or `plugin.vk`).
    pub fn read(dir: &Path, source: Source) -> Result<Self, String> {
        let read = |f: &str| fs::read_to_string(dir.join(f));
        if let Ok(text) = read(ADDON_MANIFEST) {
            let m = AddonManifest::parse(&text).map_err(|e| manifest_error(ADDON_MANIFEST, &e))?;
            return Ok(Self::of_addon(m, dir.to_path_buf(), source));
        }
        if let Ok(text) = read(PLUGIN_MANIFEST) {
            let m = PluginManifest::parse(&text).map_err(|e| manifest_error(PLUGIN_MANIFEST, &e))?;
            return Ok(Self::of_plugin(m, dir.to_path_buf(), source));
        }
        Err(format!(
            "{} has no {ADDON_MANIFEST} or {PLUGIN_MANIFEST}",
            dir.display()
        ))
    }

    /// The sha256 of its files (shown before a plugin is installed).
    pub fn sha256(&self) -> String {
        package_sha256(&self.dir)
    }
}

fn manifest_error(file: &str, e: &[veka_lang::Diagnostic]) -> String {
    let first = e
        .iter()
        .find(|d| d.is_error())
        .map(|d| d.message.clone())
        .unwrap_or_default();
    format!("{file}: {first}")
}

fn preview(dir: &Path) -> Option<PathBuf> {
    let p = dir.join("Preview.png");
    p.is_file().then_some(p)
}

/// The packages a project can see, one per id: the copy the project uses when it activates it, else the
/// one it would use (its own copy, then the newest). Add-ons then plugins, sorted by name.
pub fn packages(project: &Project) -> Vec<Package> {
    let (addons, plugins) = project.in_use();
    let mut out: Vec<Package> = Vec::new();
    for a in Library::for_project(project.root()).all() {
        out.push(Package::of_addon(a.manifest, a.dir, a.source));
    }
    for p in PluginLibrary::for_project(project.root()).all() {
        out.push(Package::of_plugin(p.manifest, p.dir, p.source));
    }
    out.sort_by_key(|p| {
        let used = match p.kind {
            PackageKind::Addon => addons.contains(&p.dir),
            PackageKind::Plugin => plugins.contains(&p.dir),
        };
        // `false` first.
        (
            !used,
            p.source != Source::Project,
            std::cmp::Reverse(p.version),
            p.source,
        )
    });
    let mut seen = std::collections::BTreeSet::new();
    out.retain(|p| seen.insert((p.kind.name(), p.id.clone())));
    out.sort_by(|a, b| {
        (a.kind == PackageKind::Plugin)
            .cmp(&(b.kind == PackageKind::Plugin))
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    out
}

/// Whether the project activates the package `id`.
pub fn is_active(project: &Project, kind: PackageKind, id: &str) -> bool {
    list(project, kind).iter().any(|d| d.id == id)
}

fn list(project: &Project, kind: PackageKind) -> &Vec<Dependency> {
    match kind {
        PackageKind::Addon => &project.manifest.addons,
        PackageKind::Plugin => &project.manifest.plugins,
    }
}

/// Activates `id` in the project (`^version`, the version the Library shows) or deactivates it, and
/// saves the manifest. Deactivating also deactivates the active packages that need it (and those that
/// need them): their ids are returned.
pub fn set_active(
    project: &mut Project,
    kind: PackageKind,
    id: &str,
    version: Version,
    active: bool,
) -> Result<Vec<String>, String> {
    let mut also = Vec::new();
    if active {
        let deps = match kind {
            PackageKind::Addon => &mut project.manifest.addons,
            PackageKind::Plugin => &mut project.manifest.plugins,
        };
        if !deps.iter().any(|d| d.id == id) {
            deps.push(Dependency {
                id: id.to_string(),
                version: VersionReq::Compatible(version),
            });
        }
    } else {
        also = turn_off(project, kind, id, &packages(project));
    }
    project.save().map_err(|e| e.to_string())?;
    Ok(also)
}

/// Takes `id` off the manifest (not saved) with the active packages of `all` that need it, whose ids are
/// returned.
fn turn_off(project: &mut Project, kind: PackageKind, id: &str, all: &[Package]) -> Vec<String> {
    let mut also = Vec::new();
    let mut off = vec![(kind, id.to_string())];
    let mut i = 0;
    while i < off.len() {
        let (k, target) = off[i].clone();
        for p in all {
            if is_active(project, p.kind, &p.id)
                && !off.iter().any(|(kk, ii)| *kk == p.kind && *ii == p.id)
                && p.needs.iter().any(|d| d.id == target)
                // An add-on needs add-ons and plugins; a plugin needs plugins.
                && (k == PackageKind::Plugin || p.kind == PackageKind::Addon)
            {
                off.push((p.kind, p.id.clone()));
                also.push(p.id.clone());
            }
        }
        i += 1;
    }
    for (k, target) in off {
        let deps = match k {
            PackageKind::Addon => &mut project.manifest.addons,
            PackageKind::Plugin => &mut project.manifest.plugins,
        };
        deps.retain(|d| d.id != target);
    }
    also
}

/// Puts the add-on `src` (a folder or an archive) in the project, and activates it: `Addons/<author>/<name>/
/// <version>/`, shared with the project. It replaces the project's own copy of another version. An add-on
/// that needs a package the project does not have is refused, and nothing changes.
pub fn add_to_project(src: &Path, project: &mut Project) -> Result<Package, String> {
    let (p, _) = inspect(src)?;
    if p.kind != PackageKind::Addon {
        return Err(format!("`{}` is a plugin: install it in Veka Editor", p.id));
    }
    let visible = packages(project);
    for need in &p.needs {
        let found = visible.iter().any(|v| {
            v.id == need.id
                && need.version.matches(v.version)
                && (v.kind == PackageKind::Addon || is_active(project, v.kind, &v.id))
        });
        if !found {
            return Err(format!(
                "{} needs {} {}: add it to the project first.",
                p.name, need.id, need.version
            ));
        }
    }
    let own = Library::with_places(vec![(Source::Project, project.root().join(ADDONS_DIR))]);
    for old in own.versions(&p.id) {
        uninstall(&old.dir)?;
    }
    let added = install(src, project.root(), Source::Project)?;
    project
        .manifest
        .addons
        .retain(|d| d.id != added.id || d.version.matches(added.version));
    set_active(project, added.kind, &added.id, added.version, true)?;
    Ok(added)
}

/// Installs the package `src` (a folder, or a `.vkaddon` / `.vkplugin` / `.zip` archive) in the library
/// folder `base` (the user's library, or a project's root): `base/Addons/<author>/<name>/<version>/` or
/// `base/Plugins/…`. An existing copy of that version is replaced. Returns the installed package.
pub fn install(src: &Path, base: &Path, source: Source) -> Result<Package, String> {
    let staging = base.join(format!(".installing-{}", unique()));
    let _ = fs::remove_dir_all(&staging);
    let result = (|| {
        let from = if src.is_dir() {
            src.to_path_buf()
        } else {
            unzip(src, &staging)?;
            package_root(&staging)
                .ok_or_else(|| format!("{} has no {ADDON_MANIFEST} or {PLUGIN_MANIFEST}", src.display()))?
        };
        let p = Package::read(&from, source)?;
        if !valid_id(&p.id) {
            return Err(format!("`{}` is not a valid id", p.id));
        }
        let (author, name) = p.id.split_once('/').expect("valid id");
        let dest = base
            .join(p.kind.dir())
            .join(author)
            .join(name)
            .join(p.version.to_string());
        if dest.exists() {
            discard(&dest)?;
        }
        copy_dir(&from, &dest)?;
        if p.kind == PackageKind::Plugin {
            mark_executables(&dest)?;
        }
        Package::read(&dest, source)
    })();
    let _ = fs::remove_dir_all(&staging);
    result
}

/// Reads the package `src` (a folder or an archive) without installing it: what to show before, and
/// the sha256 of its files as they will be installed.
pub fn inspect(src: &Path) -> Result<(Package, String), String> {
    if src.is_dir() {
        let p = Package::read(src, Source::User)?;
        let sha = p.sha256();
        return Ok((p, sha));
    }
    let staging = std::env::temp_dir().join(format!("veka-inspect-{}", unique()));
    let _ = fs::remove_dir_all(&staging);
    let r = unzip(src, &staging).and_then(|()| {
        let root = package_root(&staging)
            .ok_or_else(|| format!("{} has no {ADDON_MANIFEST} or {PLUGIN_MANIFEST}", src.display()))?;
        let mut p = Package::read(&root, Source::User)?;
        let sha = p.sha256();
        // The unpacked files go away.
        p.preview = None;
        p.dir = src.to_path_buf();
        Ok((p, sha))
    });
    let _ = fs::remove_dir_all(&staging);
    r
}

/// A name no other unpacking of this process uses at the same time (two threads inspecting or installing
/// at once each get their own folder).
fn unique() -> String {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("{}-{n}", std::process::id())
}

/// Removes an installed package (its folder, holding its manifest).
pub fn uninstall(dir: &Path) -> Result<(), String> {
    if !dir.join(ADDON_MANIFEST).is_file() && !dir.join(PLUGIN_MANIFEST).is_file() {
        return Err(format!("{} is not a package", dir.display()));
    }
    discard(dir)?;
    // `<name>/` and `<author>/` left empty go too.
    for d in dir.ancestors().skip(1).take(2) {
        if fs::read_dir(d).is_ok_and(|mut e| e.next().is_none()) {
            let _ = fs::remove_dir(d);
        }
    }
    Ok(())
}

/// What an uninstall changed in the project.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Uninstalled {
    /// The version the project uses now: another installed copy, or the one that comes with Veka.
    pub instead: Option<Version>,
    /// The packages turned off because they needed it.
    pub also: Vec<String>,
}

/// Removes the package of `dir` and keeps `project` in order: a project that activates it goes on with
/// another installed version it accepts; without one, the package is turned off.
pub fn uninstall_from(project: &mut Project, dir: &Path) -> Result<Uninstalled, String> {
    let gone = Package::read(dir, Source::User)?;
    // Who needs it is read before it goes: `set_active` looks at the installed packages.
    let before = packages(project);
    uninstall(dir)?;
    let Some(asked) = list(project, gone.kind)
        .iter()
        .find(|d| d.id == gone.id)
        .map(|d| d.version)
    else {
        return Ok(Uninstalled::default());
    };
    let other = packages(project)
        .into_iter()
        .find(|p| p.kind == gone.kind && p.id == gone.id && asked.matches(p.version));
    if let Some(p) = other {
        return Ok(Uninstalled {
            instead: Some(p.version),
            also: Vec::new(),
        });
    }
    let also = turn_off(project, gone.kind, &gone.id, &before);
    project.save().map_err(|e| e.to_string())?;
    Ok(Uninstalled { instead: None, also })
}

/// Where [`discard`] puts what it cannot delete yet, in a library folder or a project.
const REMOVED_DIR: &str = ".veka-removed";

/// Deletes a package folder. Windows does not delete the library of a plugin that a program has loaded, but
/// lets it be moved: the files go to `.veka-removed/`, emptied now or by [`clean_removed`]. When a file
/// cannot be moved either, the package stays whole.
fn discard(dir: &Path) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("{}: {e}", dir.display());
    let base = dir
        .ancestors()
        .find(|d| d.ends_with(ADDONS_DIR) || d.ends_with(PLUGINS_DIR))
        .and_then(Path::parent);
    let Some(base) = base else {
        return fs::remove_dir_all(dir).map_err(fail);
    };
    let trash = base.join(REMOVED_DIR).join(unique());
    fs::create_dir_all(&trash).map_err(fail)?;
    let result = if fs::rename(dir, trash.join("package")).is_ok() {
        Ok(())
    } else {
        move_files(dir, &trash).and_then(|()| fs::remove_dir_all(dir))
    };
    clean_removed(base);
    result.map_err(fail)
}

/// Moves every file of `dir` into `trash`, or none.
fn move_files(dir: &Path, trash: &Path) -> std::io::Result<()> {
    let mut files = Vec::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(d) = folders.pop() {
        for e in fs::read_dir(d)? {
            let e = e?;
            if e.file_type()?.is_dir() {
                folders.push(e.path());
            } else {
                files.push(e.path());
            }
        }
    }
    let mut moved: Vec<(&PathBuf, PathBuf)> = Vec::new();
    for (i, f) in files.iter().enumerate() {
        let to = trash.join(i.to_string());
        if let Err(e) = fs::rename(f, &to) {
            for (from, to) in moved {
                let _ = fs::rename(to, from);
            }
            return Err(e);
        }
        moved.push((f, to));
    }
    Ok(())
}

/// Deletes what uninstalling left in the library folder or project `base` because a program still used it.
/// What is still in use stays for the next time.
pub fn clean_removed(base: &Path) {
    let removed = base.join(REMOVED_DIR);
    let Ok(entries) = fs::read_dir(&removed) else {
        return;
    };
    for e in entries.filter_map(Result::ok) {
        let _ = fs::remove_dir_all(e.path());
    }
    let _ = fs::remove_dir(&removed);
}

/// The folder of the manifest in an unpacked archive: its root, or its only folder.
fn package_root(dir: &Path) -> Option<PathBuf> {
    let has = |d: &Path| d.join(ADDON_MANIFEST).is_file() || d.join(PLUGIN_MANIFEST).is_file();
    if has(dir) {
        return Some(dir.to_path_buf());
    }
    let entries: Vec<PathBuf> = fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .collect();
    match entries.as_slice() {
        [only] if only.is_dir() && has(only) => Some(only.clone()),
        _ => None,
    }
}

/// Unpacks a zip into `dest`. A file whose path would leave `dest` refuses the whole archive.
fn unzip(src: &Path, dest: &Path) -> Result<(), String> {
    let err = |e: &dyn std::fmt::Display| format!("{}: {e}", src.display());
    let file = fs::File::open(src).map_err(|e| err(&e))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| err(&e))?;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| err(&e))?;
        let Some(rel) = f.enclosed_name() else {
            return Err(err(&format!("`{}` leaves the package's folder", f.name())));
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
        // The permissions the archive recorded (a CLI's `0755`), without setuid, setgid or sticky bits; the
        // owner can always read and write.
        #[cfg(unix)]
        if let Some(mode) = f.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            let mode = (mode & 0o777) | 0o600;
            fs::set_permissions(&out, fs::Permissions::from_mode(mode)).map_err(|e| err(&e))?;
        }
    }
    Ok(())
}

/// Makes the `executables` of an installed plugin's manifest executable (`0755`) on macOS and Linux.
fn mark_executables(dir: &Path) -> Result<(), String> {
    let text = fs::read_to_string(dir.join(PLUGIN_MANIFEST)).map_err(|e| e.to_string())?;
    let m = PluginManifest::parse(&text).map_err(|e| manifest_error(PLUGIN_MANIFEST, &e))?;
    for rel in &m.executables {
        let path = dir.join(rel);
        // A helper for another system (`bin/tool.exe` in a macOS install) may be absent.
        if !path.is_file() {
            continue;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755))
                .map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for e in fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))? {
        let e = e.map_err(|e| e.to_string())?;
        let p = e.path();
        let target = to.join(e.file_name());
        if p.is_dir() {
            copy_dir(&p, &target)?;
        } else {
            fs::copy(&p, &target).map_err(|e| format!("{}: {e}", p.display()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::tests::tmp;
    use crate::project::Layout;
    use std::io::Write;

    /// The list names the copy that runs, not an older one of another place.
    #[test]
    fn the_list_shows_the_copy_a_project_uses() {
        let d = tmp("packages-in-use");
        let mut project = Project::create(&d, "Demo", Layout::Folder).unwrap();
        let plugins = project.root().join(PLUGINS_DIR);
        let plugin = |dir: &str, version: &str| {
            let text = format!(
                r#"{{ id: "ada/scene", name: "Scene", version: "{version}", abi: "1.0", kind: "runtime" }}"#
            );
            write(&plugins.join(dir).join(PLUGIN_MANIFEST), &text);
        };
        let shown = |p: &Project| {
            let all = packages(p);
            let mut found = all.iter().filter(|p| p.id == "ada/scene");
            let version = found.next().unwrap().version;
            assert!(found.next().is_none(), "one line per id");
            version
        };
        plugin("ada/scene/1.0.0", "1.0.0");
        plugin("ada/scene/2.0.0", "2.0.0");
        assert_eq!(shown(&project), Version::new(2, 0, 0), "not active: the newest");

        // The project asks for the first one.
        project.manifest.plugins = vec![Dependency {
            id: "ada/scene".into(),
            version: VersionReq::parse("^1.0").unwrap(),
        }];
        assert_eq!(shown(&project), Version::new(1, 0, 0));
        assert_eq!(
            project.resolve_plugins().unwrap()[0].manifest.version,
            Version::new(1, 0, 0)
        );
    }

    #[test]
    fn an_add_on_is_added_to_a_project() {
        let d = tmp("add-to-project");
        let mut project = Project::create(&d, "App", Layout::Folder).unwrap();
        let addon = |version: &str, more: &str| {
            let dir = d.join(format!("sparks-{version}"));
            write(
                &dir.join("addon.vk"),
                &format!(
                    "{{ id: \"ada/sparks\", name: \"Sparks\", version: \"{version}\", entry: \"a.vk\"{more} }}"
                ),
            );
            write(&dir.join("a.vk"), "view A {}");
            dir
        };
        let own = project.root().join("Addons/ada/sparks");

        // What it needs is missing: nothing changes.
        let needy = addon("0.9.0", ", plugins: [{ id: \"ada/none\", version: \"^1.0\" }]");
        let e = add_to_project(&needy, &mut project).unwrap_err();
        assert!(e.contains("ada/none"), "{e}");
        assert!(!own.exists() && project.manifest.addons.is_empty());

        add_to_project(&addon("1.0.0", ""), &mut project).unwrap();
        assert!(own.join("1.0.0/addon.vk").is_file());
        let saved = Project::open(project.root()).unwrap();
        assert!(is_active(&saved, PackageKind::Addon, "ada/sparks"));
        assert!(saved.resolve_addons().is_ok());

        // A version that breaks compatibility replaces the copy and the request.
        add_to_project(&addon("2.0.0", ""), &mut project).unwrap();
        assert!(!own.join("1.0.0").exists());
        let saved = Project::open(project.root()).unwrap();
        assert_eq!(saved.manifest.addons.len(), 1);
        let used = saved.resolve_addons().unwrap();
        assert_eq!(used.addons[0].manifest.version, Version::new(2, 0, 0));
    }

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn zip_of(dir: &Path, out: &Path, prefix: &str) {
        let mut z = zip::ZipWriter::new(fs::File::create(out).unwrap());
        let opts = zip::write::SimpleFileOptions::default();
        let mut files = Vec::new();
        crate::library::collect(dir, dir, &mut files);
        for rel in files {
            z.start_file(format!("{prefix}{rel}"), opts).unwrap();
            z.write_all(&fs::read(dir.join(&rel)).unwrap()).unwrap();
        }
        z.finish().unwrap();
    }

    /// A project that uses an older copy goes on with the other version when that copy is uninstalled.
    #[test]
    fn uninstalling_keeps_another_version_or_turns_it_off() {
        let d = tmp("uninstall-from");
        let mut project = Project::create(&d, "App", Layout::Folder).unwrap();
        let id = "veka/uninstall-test";
        let dir = |v: &str| project.root().join("Plugins").join(id).join(v);
        let (old, new) = (dir("0.2.0"), dir("0.2.2"));
        for (dir, v) in [(&old, "0.2.0"), (&new, "0.2.2")] {
            write(
                &dir.join(PLUGIN_MANIFEST),
                &format!(r#"{{ id: "{id}", name: "Test", version: "{v}", abi: "1.0" }}"#),
            );
            write(&dir.join("bin/x.dll"), "binary");
        }
        set_active(&mut project, PackageKind::Plugin, id, Version::new(0, 2, 0), true).unwrap();
        let r = uninstall_from(&mut project, &old).unwrap();
        assert_eq!(r.instead, Some(Version::new(0, 2, 2)));
        assert!(!old.exists() && is_active(&project, PackageKind::Plugin, id));
        let r = uninstall_from(&mut project, &new).unwrap();
        assert_eq!(r, Uninstalled::default());
        let saved = Project::open(project.root()).unwrap();
        assert!(!is_active(&saved, PackageKind::Plugin, id));
        assert!(!project.root().join(REMOVED_DIR).exists());
    }

    /// Windows keeps the library of a loaded plugin: the package goes all the same.
    #[cfg(windows)]
    #[test]
    fn uninstalls_a_plugin_whose_library_is_loaded() {
        use windows::Win32::Foundation::FreeLibrary;
        use windows::Win32::System::LibraryLoader::LoadLibraryW;
        use windows::core::HSTRING;
        let d = tmp("uninstall-loaded");
        let dir = d.join("Plugins/veka/loaded/1.0.0");
        write(
            &dir.join(PLUGIN_MANIFEST),
            r#"{ id: "veka/loaded", name: "Loaded", version: "1.0.0", abi: "1.0" }"#,
        );
        let dll = dir.join("bin/x.dll");
        fs::create_dir_all(dll.parent().unwrap()).unwrap();
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32/version.dll");
        fs::copy(system, &dll).unwrap();
        // SAFETY: a library of the system, freed below.
        let lib = unsafe { LoadLibraryW(&HSTRING::from(dll.as_os_str())) }.unwrap();
        assert!(fs::remove_file(&dll).is_err(), "the library is in use");
        uninstall(&dir).unwrap();
        assert!(!d.join("Plugins/veka").exists());
        // SAFETY: loaded above.
        unsafe { FreeLibrary(lib) }.unwrap();
        clean_removed(&d);
        assert!(!d.join(REMOVED_DIR).exists());
    }

    #[test]
    fn install_activate_uninstall() {
        let d = tmp("packages");
        let lib = d.join("Library");
        let mut project = Project::create(&d, "App", Layout::Folder).unwrap();
        // An add-on (folder) that needs a plugin (zip with a top folder).
        let addon = d.join("src/fireworks");
        write(
            &addon.join(ADDON_MANIFEST),
            r#"{ id: "tmb/fireworks", name: "Fireworks", version: "1.2.0", entry: "Main.vk", permissions: ["files"],
                plugins: [{ id: "veka/sfml", version: "^1.0" }] }"#,
        );
        write(&addon.join("Main.vk"), "view Fireworks {\n    Text(\"*\")\n}\n");
        let plugin = d.join("src/sfml");
        write(
            &plugin.join(PLUGIN_MANIFEST),
            r#"{ id: "veka/sfml", name: "SFML", version: "1.0.0", abi: "1.0", author: "Veka" }"#,
        );
        write(&plugin.join("bin/x.so"), "binary");
        let archive = d.join("sfml-1.0.0.vkplugin");
        zip_of(&plugin, &archive, "sfml/");

        let (p, sha) = inspect(&archive).unwrap();
        assert_eq!(
            (p.kind, p.id.as_str(), p.author.as_str()),
            (PackageKind::Plugin, "veka/sfml", "Veka")
        );
        assert_eq!(sha, package_sha256(&plugin));
        let installed = install(&archive, &lib, Source::User).unwrap();
        assert_eq!(installed.dir, lib.join("Plugins/veka/sfml/1.0.0"));
        assert!(installed.dir.join("bin/x.so").is_file());
        // Into the project, for git.
        let a = install(&addon, project.root(), Source::Project).unwrap();
        assert_eq!(a.dir, project.root().join("Addons/tmb/fireworks/1.2.0"));
        assert_eq!(a.permissions, ["files"]);

        // The Library of the project sees both. Only the project's own are looked at: the list also has what
        // the machine running the test has in its user library.
        install(&archive, project.root(), Source::Project).unwrap();
        let all = packages(&project);
        let ids: Vec<&str> = all
            .iter()
            .filter(|p| p.source == Source::Project)
            .map(|p| p.id.as_str())
            .collect();
        assert_eq!(ids, ["tmb/fireworks", "veka/sfml"]);

        set_active(
            &mut project,
            PackageKind::Plugin,
            "veka/sfml",
            Version::new(1, 0, 0),
            true,
        )
        .unwrap();
        set_active(
            &mut project,
            PackageKind::Addon,
            "tmb/fireworks",
            Version::new(1, 2, 0),
            true,
        )
        .unwrap();
        let reopened = Project::open(project.root()).unwrap();
        assert_eq!(reopened.manifest.plugins[0].version.to_string(), "^1.0.0");
        assert!(is_active(&reopened, PackageKind::Addon, "tmb/fireworks"));
        // Off: the add-on that needs it goes off too.
        let also = set_active(
            &mut project,
            PackageKind::Plugin,
            "veka/sfml",
            Version::new(1, 0, 0),
            false,
        )
        .unwrap();
        assert_eq!(also, ["tmb/fireworks"]);
        assert!(project.manifest.addons.is_empty() && project.manifest.plugins.is_empty());

        uninstall(&installed.dir).unwrap();
        assert!(!lib.join("Plugins/veka").exists());
        assert!(uninstall(&d).is_err());
    }

    #[test]
    fn archives_cannot_leave_their_folder() {
        let d = tmp("packages-slip");
        let archive = d.join("evil.vkaddon");
        let mut z = zip::ZipWriter::new(fs::File::create(&archive).unwrap());
        let opts = zip::write::SimpleFileOptions::default();
        z.start_file("addon.vk", opts).unwrap();
        z.write_all(br#"{ id: "a/b", name: "B", version: "1.0.0", entry: "x.vk" }"#)
            .unwrap();
        z.start_file("../../escaped.txt", opts).unwrap();
        z.write_all(b"no").unwrap();
        z.finish().unwrap();
        let e = install(&archive, &d.join("Library"), Source::User).unwrap_err();
        assert!(e.contains("leaves the package's folder"), "{e}");
        assert!(!d.join("escaped.txt").exists() && !d.parent().unwrap().join("escaped.txt").exists());
        assert!(inspect(&d.join("missing.vkaddon")).is_err());
    }

    /// A CLI shipped in a `.vkplugin`: executable after the install, from the mode the zip recorded or
    /// from `executables` of `plugin.vk` (a zip made on Windows records no mode).
    #[cfg(unix)]
    #[test]
    fn plugin_executables_keep_their_execute_bit() {
        use std::os::unix::fs::PermissionsExt;
        let d = tmp("packages-exec");
        let archive = d.join("lyoka.vkplugin");
        let mut z = zip::ZipWriter::new(fs::File::create(&archive).unwrap());
        let plain = zip::write::SimpleFileOptions::default();
        z.start_file("plugin.vk", plain).unwrap();
        z.write_all(
            br#"{ id: "tmb/lyoka", name: "Lyoka", version: "0.1.1", abi: "1.2", executables: ["bin/helper"] }"#,
        )
        .unwrap();
        z.start_file("bin/lyoka", plain.unix_permissions(0o4755)).unwrap();
        z.write_all(b"#!/bin/sh\necho lyoka\n").unwrap();
        z.start_file("bin/helper", plain.unix_permissions(0o644)).unwrap();
        z.write_all(b"#!/bin/sh\necho helper\n").unwrap();
        z.start_file("README.md", plain.unix_permissions(0o644)).unwrap();
        z.write_all(b"hi").unwrap();
        z.finish().unwrap();
        for base in [d.join("Library"), d.join("Project")] {
            let p = install(&archive, &base, Source::User).unwrap();
            let mode = |rel: &str| fs::metadata(p.dir.join(rel)).unwrap().permissions().mode() & 0o7777;
            assert_eq!(mode("bin/lyoka"), 0o755, "mode of the zip, without setuid");
            assert_eq!(mode("bin/helper"), 0o755, "declared in `executables`");
            assert_eq!(mode("README.md"), 0o644);
            let out = std::process::Command::new(p.dir.join("bin/lyoka"))
                .output()
                .unwrap();
            assert_eq!(out.stdout, b"lyoka\n");
        }
    }

    #[test]
    fn executables_are_paths_inside_the_plugin() {
        let m = PluginManifest::parse(
            r#"{ id: "a/b", name: "B", version: "1.0.0", abi: "1.2", executables: ["bin/b", "bin/b.exe"] }"#,
        )
        .unwrap();
        assert_eq!(m.executables, ["bin/b", "bin/b.exe"]);
        assert!(
            PluginManifest::parse(
                r#"{ id: "a/b", name: "B", version: "1.0.0", abi: "1.2", executables: ["../x"] }"#
            )
            .is_err()
        );
    }
}
