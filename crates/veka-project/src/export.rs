//! Exporting a project as an app: Veka's player (`VekaPlayer`, already built) under the app's name, with
//! the project's files, its add-ons and its plugins. Nothing is compiled.
//!
//! ```text
//! Windows / Linux                    macOS
//! MyApp/                             MyApp.app/Contents/
//! ├─ MyApp.exe   (the player)        ├─ Info.plist
//! ├─ app/        (the project)       ├─ MacOS/MyApp        (the player)
//! │  ├─ MyApp.veka, Sources/…        ├─ Resources/app/     (the project)
//! │  └─ Addons/<author>/<name>/      ├─ Resources/AppIcon.icns
//! └─ plugins/<author>/<name>/        └─ PlugIns/<author>/<name>/
//! ```
//!
//! - The add-ons the project activates (and those they need) go with the sources: they are only `.vk`.
//! - The `runtime` plugins it activates go next to the player, with only the library of the target; the
//!   person exporting can leave some out. `editor` and `host` plugins never go.
//! - A plugin with no library for the target makes the export impossible, with the reason.
//! - The exported app loads only the plugins of its own `plugins/` folder ([`app_plugin_dir`]); its
//!   manifest activates only those.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use veka_ui::StringCatalog;

use crate::library::{ADDONS_DIR, Installed};
use crate::plugin::{InstalledPlugin, PLUGINS_DIR, PluginKind};
use crate::project::Project;

/// The folder of the project inside an exported app.
pub const APP_DIR: &str = "app";

/// What an app is exported for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Windows,
    MacOs,
    Linux,
}

impl Target {
    /// The system Veka runs on: an app is exported for it (the player is the one installed with Veka).
    pub fn current() -> Option<Self> {
        if cfg!(windows) {
            Some(Target::Windows)
        } else if cfg!(target_os = "macos") {
            Some(Target::MacOs)
        } else if cfg!(target_os = "linux") {
            Some(Target::Linux)
        } else {
            None
        }
    }

    /// Its key in `binaries` of `plugin.vk`.
    pub fn name(self) -> &'static str {
        match self {
            Target::Windows => "windows",
            Target::MacOs => "macos",
            Target::Linux => "linux",
        }
    }
}

/// A plugin the project activates, and whether it can go.
#[derive(Clone, Debug)]
pub struct PlannedPlugin {
    pub plugin: InstalledPlugin,
    /// Why it cannot go (no library for the target): the export is impossible while it is included.
    pub problem: Option<String>,
}

/// What an export takes.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub addons: Vec<Installed>,
    /// The `runtime` plugins (the others never go).
    pub plugins: Vec<PlannedPlugin>,
    /// Why the project cannot be exported as it is (add-ons or plugins that cannot be resolved).
    pub errors: Vec<String>,
}

/// What exporting `project` for `target` takes.
pub fn plan(project: &Project, target: Target) -> Plan {
    let mut plan = Plan::default();
    match project.resolve_addons() {
        Ok(r) => plan.addons = r.addons,
        Err(e) => plan.errors.extend(e),
    }
    match project.resolve_plugins() {
        Ok(list) => {
            for p in list
                .into_iter()
                .filter(|p| p.manifest.kind == PluginKind::Runtime)
            {
                let problem = (!p.manifest.binaries.contains_key(target.name())).then(|| {
                    format!(
                        "{} has no library for {} (`binaries` of plugin.vk): leave it out, or get a version that has one",
                        p.title(),
                        target.name()
                    )
                });
                plan.plugins.push(PlannedPlugin { plugin: p, problem });
            }
        }
        Err(e) => plan.errors.extend(e),
    }
    plan
}

/// A name for files: the app's name without characters a file name cannot hold.
pub fn file_name(name: &str) -> String {
    let n: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let n = n.trim().trim_end_matches('.').to_string();
    if n.is_empty() { "App".into() } else { n }
}

/// Exports `project` into the folder `dest` for `target`, with the player `player` (`VekaPlayer`),
/// leaving out the plugins of `excluded` (ids). Returns the app: `dest/MyApp/` or `dest/MyApp.app`. An
/// existing app of that name is replaced.
pub fn export(
    project: &Project,
    dest: &Path,
    target: Target,
    player: &Path,
    excluded: &[String],
) -> Result<PathBuf, String> {
    let plan = plan(project, target);
    if !plan.errors.is_empty() {
        return Err(plan.errors.join("\n"));
    }
    let plugins: Vec<&PlannedPlugin> = plan
        .plugins
        .iter()
        .filter(|p| !excluded.contains(&p.plugin.manifest.id))
        .collect();
    if let Some(problem) = plugins.iter().find_map(|p| p.problem.clone()) {
        return Err(problem);
    }
    if !player.is_file() {
        return Err(format!(
            "the player of Veka ({}) was not found: reinstall Veka",
            player.display()
        ));
    }
    // Inside the project, the app would be copied into itself.
    if canonical(dest).starts_with(canonical(project.root())) {
        return Err("choose a folder outside the project to export the app into".into());
    }
    let name = file_name(&project.manifest.nom);
    let (app, exe, project_dir, plugin_dir) = match target {
        Target::MacOs => {
            let app = dest.join(format!("{name}.app"));
            let c = app.join("Contents");
            (
                app.clone(),
                c.join("MacOS").join(&name),
                c.join("Resources").join(APP_DIR),
                c.join("PlugIns"),
            )
        }
        Target::Windows => {
            let app = dest.join(&name);
            (
                app.clone(),
                app.join(format!("{name}.exe")),
                app.join(APP_DIR),
                app.join("plugins"),
            )
        }
        Target::Linux => {
            let app = dest.join(&name);
            (
                app.clone(),
                app.join(&name),
                app.join(APP_DIR),
                app.join("plugins"),
            )
        }
    };
    if app.exists() {
        fs::remove_dir_all(&app).map_err(|e| format!("{}: {e}", app.display()))?;
    }
    // The project, without its own add-ons and plugins (the resolved ones are copied below).
    copy_dir(project.root(), &project_dir, &|rel: &Path| {
        let first = rel
            .components()
            .next()
            .map(|c| c.as_os_str().to_string_lossy().into_owned());
        let first = first.unwrap_or_default();
        // Nor what is only for the people and the assistants who write the app.
        let notes = first == "AGENTS.md" || first == "CLAUDE.md";
        !(first.starts_with('.') || notes || first == ADDONS_DIR || first == PLUGINS_DIR || first == "target")
    })?;
    // The exported manifest activates only the plugins that go (the others would be missing).
    let mut exported = Project::open(&project_dir).map_err(|e| format!("{}: {e}", project_dir.display()))?;
    let going: Vec<&str> = plugins.iter().map(|p| p.plugin.manifest.id.as_str()).collect();
    exported
        .manifest
        .plugins
        .retain(|d| going.contains(&d.id.as_str()));
    exported.save().map_err(|e| e.to_string())?;
    for a in &plan.addons {
        let to = project_dir.join(ADDONS_DIR).join(&a.manifest.id);
        copy_dir(&a.dir, &to, &|_| true)?;
    }
    for p in plugins {
        let m = &p.plugin.manifest;
        // Only the library of the target.
        let others: Vec<PathBuf> = m
            .binaries
            .iter()
            .filter(|(k, _)| k.as_str() != target.name())
            .map(|(_, v)| PathBuf::from(v))
            .collect();
        copy_dir(&p.plugin.dir, &plugin_dir.join(&m.id), &|rel: &Path| {
            !others.iter().any(|o| o == rel)
        })?;
        // Its panels belong to Veka Editor only.
        let manifest = plugin_dir.join(&m.id).join(crate::plugin::PLUGIN_MANIFEST);
        if let Some(t) = std::fs::read_to_string(&manifest)
            .ok()
            .and_then(|t| crate::plugin::manifest_without_editor(&t))
        {
            std::fs::write(&manifest, t).map_err(|e| e.to_string())?;
        }
    }
    copy_file(player, &exe)?;
    // Windows shows the icon the program holds: the `.ico` next to the project's icon.
    #[cfg(windows)]
    if target == Target::Windows
        && let Some(icon) = &project.manifest.icone
    {
        let ico = project.resolve(icon).with_extension("ico");
        if ico.is_file() {
            let bytes = fs::read(&ico).map_err(|e| format!("{}: {e}", ico.display()))?;
            crate::exe_icon::set(&exe, &bytes)?;
        }
    }
    if target == Target::MacOs {
        let contents = app.join("Contents");
        let icon = project.manifest.icone.as_ref().map(|i| project.resolve(i));
        let has_icon = icon
            .as_deref()
            .is_some_and(|i| mac_icon(i, &contents.join("Resources/AppIcon.icns")));
        fs::write(contents.join("Info.plist"), info_plist(project, &name, has_icon))
            .map_err(|e| e.to_string())?;
        mac_sign(&app)?;
    }
    Ok(app)
}

/// `path` with its links resolved, even when its end does not exist yet.
fn canonical(path: &Path) -> PathBuf {
    let mut rest = Vec::new();
    let mut p = path;
    loop {
        if let Ok(c) = p.canonicalize() {
            return rest.iter().rev().fold(c, |c, n| c.join(n));
        }
        match (p.parent(), p.file_name()) {
            (Some(parent), Some(n)) => {
                rest.push(n.to_os_string());
                p = parent;
            }
            _ => return path.to_path_buf(),
        }
    }
}

/// Where an exported app's player finds its project: `app/` next to it, or `Contents/Resources/app`.
pub fn app_project_dir(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?;
    if dir.ends_with("Contents/MacOS") {
        return Some(dir.parent()?.join("Resources").join(APP_DIR));
    }
    Some(dir.join(APP_DIR))
}

/// Where an exported app's player finds its plugins: `plugins/` next to it, or `Contents/PlugIns`.
pub fn app_plugin_dir(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?;
    if dir.ends_with("Contents/MacOS") {
        return Some(dir.parent()?.join("PlugIns"));
    }
    Some(dir.join("plugins"))
}

/// `CFBundleDocumentTypes`: the kinds of documents the app opens (empty without any).
fn document_types(m: &crate::Manifest) -> String {
    if m.documents.is_empty() {
        return String::new();
    }
    let mut s = String::from("\t<key>CFBundleDocumentTypes</key>\n\t<array>\n");
    for d in &m.documents {
        s += "\t\t<dict>\n\t\t\t<key>CFBundleTypeName</key>\n";
        s += &format!("\t\t\t<string>{}</string>\n", escape(&d.nom));
        s += "\t\t\t<key>CFBundleTypeRole</key>\n\t\t\t<string>Editor</string>\n";
        s += "\t\t\t<key>LSHandlerRank</key>\n\t\t\t<string>Owner</string>\n";
        s += "\t\t\t<key>CFBundleTypeExtensions</key>\n\t\t\t<array>\n";
        for x in &d.extensions {
            s += &format!("\t\t\t\t<string>{}</string>\n", escape(x));
        }
        s += "\t\t\t</array>\n\t\t</dict>\n";
    }
    s + "\t</array>\n"
}

/// `CFBundleLocalizations`: the languages of the app's catalogs, with the one they are written in. macOS
/// translates the lines it adds to the menus (Fill, Center…) only into a language the bundle declares.
/// Empty without a catalog.
fn localizations(project: &Project) -> String {
    let mut source = None;
    let mut languages = BTreeSet::new();
    for path in project.string_catalogs() {
        let Ok(text) = fs::read_to_string(path) else {
            continue;
        };
        if let Ok(catalog) = StringCatalog::parse(&text) {
            languages.extend(catalog.languages());
            languages.insert(catalog.source_language.clone());
            source.get_or_insert(catalog.source_language);
        }
    }
    let Some(source) = source else {
        return String::new();
    };
    let list: String = languages
        .iter()
        .map(|l| format!("\t\t<string>{}</string>\n", escape(l)))
        .collect();
    format!(
        "\t<key>CFBundleDevelopmentRegion</key>\n\t<string>{}</string>\n\
         \t<key>CFBundleLocalizations</key>\n\t<array>\n{list}\t</array>\n",
        escape(&source)
    )
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn info_plist(project: &Project, name: &str, icon: bool) -> String {
    let m = &project.manifest;
    let version = if m.version.is_empty() { "1.0" } else { &m.version };
    let icon = if icon {
        "\t<key>CFBundleIconFile</key>\n\t<string>AppIcon</string>\n"
    } else {
        ""
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleName</key>
	<string>{n}</string>
	<key>CFBundleDisplayName</key>
	<string>{n}</string>
	<key>CFBundleIdentifier</key>
	<string>{id}</string>
	<key>CFBundleExecutable</key>
	<string>{exe}</string>
{icon}	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>{v}</string>
	<key>CFBundleVersion</key>
	<string>{v}</string>
	<key>LSMinimumSystemVersion</key>
	<string>11.0</string>
	<key>NSHighResolutionCapable</key>
	<true/>
{languages}{docs}</dict>
</plist>
"#,
        n = escape(&m.nom),
        id = escape(&m.id),
        exe = escape(name),
        languages = localizations(project),
        docs = document_types(m),
        v = escape(version),
    )
}

/// An ad hoc signature of the whole app (Apple Silicon runs only signed code; the player's own signature
/// does not cover the bundle it is copied into). Only on macOS: elsewhere the app is left as it is.
fn mac_sign(app: &Path) -> Result<(), String> {
    if !cfg!(target_os = "macos") {
        return Ok(());
    }
    let out = std::process::Command::new("codesign")
        .args(["--force", "--deep", "--sign", "-"])
        .arg(app)
        .output()
        .map_err(|e| format!("codesign: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "codesign: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// `AppIcon.icns` from the project's icon (a PNG), with `sips` and `iconutil` (macOS only).
fn mac_icon(png: &Path, icns: &Path) -> bool {
    if !cfg!(target_os = "macos") || !png.is_file() {
        return false;
    }
    let set = icns.with_extension("iconset");
    let _ = fs::remove_dir_all(&set);
    if fs::create_dir_all(&set).is_err() {
        return false;
    }
    let mut ok = true;
    for size in [16u32, 32, 128, 256, 512] {
        for (scale, suffix) in [(1, ""), (2, "@2x")] {
            let px = (size * scale).to_string();
            let out = set.join(format!("icon_{size}x{size}{suffix}.png"));
            ok &= std::process::Command::new("sips")
                .args(["-z", &px, &px])
                .arg(png)
                .arg("--out")
                .arg(&out)
                .output()
                .is_ok_and(|o| o.status.success());
        }
    }
    ok = ok
        && std::process::Command::new("iconutil")
            .args(["-c", "icns"])
            .arg(&set)
            .arg("-o")
            .arg(icns)
            .output()
            .is_ok_and(|o| o.status.success());
    let _ = fs::remove_dir_all(&set);
    ok
}

fn copy_file(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(d) = to.parent() {
        fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    fs::copy(from, to)
        .map(|_| ())
        .map_err(|e| format!("{}: {e}", from.display()))
}

/// Copies the files of `from` whose path (relative to `from`) `keep` accepts.
fn copy_dir(from: &Path, to: &Path, keep: &dyn Fn(&Path) -> bool) -> Result<(), String> {
    fn walk(base: &Path, dir: &Path, to: &Path, keep: &dyn Fn(&Path) -> bool) -> Result<(), String> {
        for e in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let e = e.map_err(|e| e.to_string())?;
            let p = e.path();
            let rel = p.strip_prefix(base).expect("inside");
            if !keep(rel) {
                continue;
            }
            if p.is_dir() {
                fs::create_dir_all(to.join(rel)).map_err(|e| e.to_string())?;
                walk(base, &p, to, keep)?;
            } else {
                copy_file(&p, &to.join(rel))?;
            }
        }
        Ok(())
    }
    fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    walk(from, from, to, keep)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::tests::tmp;
    use crate::project::Layout;
    use crate::{Dependency, VersionReq};

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn dep(id: &str, v: &str) -> Dependency {
        Dependency {
            id: id.into(),
            version: VersionReq::parse(v).unwrap(),
        }
    }

    /// A project with an add-on, a runtime plugin for every system, one for Windows only, and an editor
    /// plugin.
    fn project(d: &Path) -> Project {
        let mut p = Project::create(d, "My App", Layout::Folder).unwrap();
        let root = p.root().to_path_buf();
        write(
            &root.join("Addons/tmb/fireworks/addon.vk"),
            r#"{ id: "tmb/fireworks", name: "Fireworks", version: "1.2.0", entry: "Main.vk" }"#,
        );
        write(
            &root.join("Addons/tmb/fireworks/Main.vk"),
            "view Fireworks {\n    Text(\"*\")\n}\n",
        );
        write(
            &root.join("Plugins/veka/sfml/plugin.vk"),
            r#"{ id: "veka/sfml", name: "SFML", version: "1.0.0", abi: "1.0", kind: "runtime",
                binaries: { windows: "bin/sfml.dll", macos: "bin/libsfml.dylib", linux: "bin/libsfml.so" } }"#,
        );
        for b in ["sfml.dll", "libsfml.dylib", "libsfml.so"] {
            write(&root.join("Plugins/veka/sfml/bin").join(b), "binary");
        }
        write(&root.join("Plugins/veka/sfml/LICENSE"), "MIT");
        write(
            &root.join("Plugins/tmb/win/plugin.vk"),
            r#"{ id: "tmb/win", name: "Win", version: "1.0.0", abi: "1.0", kind: "runtime",
                binaries: { windows: "bin/win.dll" } }"#,
        );
        write(&root.join("Plugins/tmb/win/bin/win.dll"), "binary");
        write(
            &root.join("Plugins/tmb/tools/plugin.vk"),
            r#"{ id: "tmb/tools", name: "Tools", version: "1.0.0", abi: "1.0", kind: "editor",
                binaries: { linux: "bin/libtools.so" } }"#,
        );
        write(&root.join("Plugins/tmb/tools/bin/libtools.so"), "binary");
        write(&root.join(".git/HEAD"), "ref");
        write(&root.join("target/debug/x"), "build");
        p.manifest.addons = vec![dep("tmb/fireworks", "^1.0")];
        p.manifest.plugins = vec![
            dep("veka/sfml", "^1.0"),
            dep("tmb/win", "^1.0"),
            dep("tmb/tools", "^1.0"),
        ];
        p.save().unwrap();
        p
    }

    #[test]
    fn the_plist_declares_the_documents() {
        let mut m = crate::Manifest::new("Notes");
        assert_eq!(document_types(&m), "");
        m.documents = vec![crate::DocumentSpec {
            nom: "Note".into(),
            extensions: vec!["note".into()],
        }];
        let d = document_types(&m);
        assert!(d.contains("<key>CFBundleDocumentTypes</key>"), "{d}");
        assert!(
            d.contains("<string>Note</string>") && d.contains("<string>note</string>"),
            "{d}"
        );
    }

    #[test]
    fn a_mac_app_declares_the_languages_of_its_catalogs() {
        let d = tmp("languages");
        let p = project(&d.join("project"));
        let player = d.join("VekaPlayer");
        write(&player, "player");
        let player = if cfg!(target_os = "macos") {
            PathBuf::from("/usr/bin/true")
        } else {
            player
        };
        let plist = |dest: &str| {
            let app = export(&p, &d.join(dest), Target::MacOs, &player, &["tmb/win".into()]).unwrap();
            fs::read_to_string(app.join("Contents/Info.plist")).unwrap()
        };
        assert!(!plist("before").contains("CFBundleLocalizations"));
        write(
            &p.root().join("Ressources/Localizable.vktrad"),
            r#"{"sourceLanguage":"en","strings":{"Save":{"localizations":{
                "fr":{"stringUnit":{"state":"translated","value":"Enregistrer"}}}}}}"#,
        );
        let after = plist("after");
        for wanted in [
            "<key>CFBundleDevelopmentRegion</key>\n\t<string>en</string>",
            "<key>CFBundleLocalizations</key>\n\t<array>\n\t\t<string>en</string>\n\t\t<string>fr</string>\n\t</array>",
        ] {
            assert!(after.contains(wanted), "{after}");
        }
    }

    #[test]
    fn plan_and_export() {
        let d = tmp("export");
        let p = project(&d.join("project"));
        let player = d.join("VekaPlayer");
        write(&player, "player");
        let dest = d.join("out");

        // The plan: the add-on, the runtime plugins (not the editor one), and what cannot go.
        let plan = plan(&p, Target::Linux);
        assert!(plan.errors.is_empty(), "{:?}", plan.errors);
        let addons: Vec<&str> = plan.addons.iter().map(|a| a.manifest.id.as_str()).collect();
        assert_eq!(addons, ["tmb/fireworks"]);
        let plugins: Vec<(&str, bool)> = plan
            .plugins
            .iter()
            .map(|p| (p.plugin.manifest.id.as_str(), p.problem.is_some()))
            .collect();
        assert_eq!(plugins, [("veka/sfml", false), ("tmb/win", true)]);

        // A plugin with no library for the target stops the export, unless it is left out.
        let e = export(&p, &dest, Target::Linux, &player, &[]).unwrap_err();
        assert!(e.contains("Win 1.0.0 has no library for linux"), "{e}");
        assert!(!dest.join("My App").exists());
        let e = export(&p, &dest, Target::Linux, &d.join("nothing"), &["tmb/win".into()]).unwrap_err();
        assert!(e.contains("was not found"), "{e}");

        let app = export(&p, &dest, Target::Linux, &player, &["tmb/win".into()]).unwrap();
        assert_eq!(app, dest.join("My App"));
        assert_eq!(fs::read_to_string(app.join("My App")).unwrap(), "player");
        let project_dir = app.join("app");
        assert!(project_dir.join("Sources/App.vk").is_file());
        assert!(project_dir.join("Addons/tmb/fireworks/Main.vk").is_file());
        for gone in [".git", "target", "Plugins"] {
            assert!(!project_dir.join(gone).exists(), "{gone}");
        }
        let sfml = app.join("plugins/veka/sfml");
        assert!(sfml.join("bin/libsfml.so").is_file());
        assert!(sfml.join("LICENSE").is_file());
        assert!(!sfml.join("bin/sfml.dll").exists());
        assert!(!sfml.join("bin/libsfml.dylib").exists());
        assert!(!app.join("plugins/tmb").exists());
        // Its manifest activates only the plugin that went, which the app finds in its own folder.
        let exported = Project::open(&project_dir).unwrap();
        let ids: Vec<&str> = exported.manifest.plugins.iter().map(|d| d.id.as_str()).collect();
        assert_eq!(ids, ["veka/sfml"]);
        let exe = app.join("My App");
        assert_eq!(app_project_dir(&exe).unwrap(), project_dir);
        let lib = crate::PluginLibrary::with_places(vec![(
            crate::library::Source::Bundled,
            app_plugin_dir(&exe).unwrap(),
        )]);
        let found = exported.resolve_plugins_in(&lib).unwrap();
        assert_eq!(found[0].dir, sfml);
        let addons = exported.resolve_addons().unwrap();
        assert_eq!(addons.addons[0].dir, project_dir.join("Addons/tmb/fireworks"));

        let e = export(
            &p,
            &p.root().join("Builds"),
            Target::Linux,
            &player,
            &["tmb/win".into()],
        )
        .unwrap_err();
        assert!(e.contains("outside the project"), "{e}");

        // Exported again: replaced.
        write(&app.join("stale.txt"), "x");
        export(&p, &dest, Target::Linux, &player, &["tmb/win".into()]).unwrap();
        assert!(!app.join("stale.txt").exists());

        // macOS: a bundle (signed on a Mac, which needs a real program as the player).
        let mac_player = if cfg!(target_os = "macos") {
            PathBuf::from("/usr/bin/true")
        } else {
            player.clone()
        };
        let app = export(&p, &dest, Target::MacOs, &mac_player, &["tmb/win".into()]).unwrap();
        assert_eq!(app, dest.join("My App.app"));
        let c = app.join("Contents");
        assert!(c.join("MacOS/My App").is_file());
        assert!(c.join("Resources/app/Sources/App.vk").is_file());
        assert!(c.join("PlugIns/veka/sfml/bin/libsfml.dylib").is_file());
        assert!(!c.join("PlugIns/veka/sfml/bin/libsfml.so").exists());
        let plist = fs::read_to_string(c.join("Info.plist")).unwrap();
        assert!(
            plist.contains("<key>CFBundleExecutable</key>\n\t<string>My App</string>"),
            "{plist}"
        );
        let exe = c.join("MacOS/My App");
        assert_eq!(app_project_dir(&exe).unwrap(), c.join("Resources/app"));
        assert_eq!(app_plugin_dir(&exe).unwrap(), c.join("PlugIns"));

        // Windows: the player as an .exe.
        let app = export(&p, &dest, Target::Windows, &player, &[]).unwrap();
        assert!(app.join("My App.exe").is_file());
        assert!(app.join("plugins/tmb/win/bin/win.dll").is_file());
        assert!(!app.join("plugins/veka/sfml/bin/libsfml.so").exists());
    }

    #[test]
    fn file_names() {
        assert_eq!(file_name("My: App?"), "My_ App_");
        assert_eq!(file_name(" . "), "App");
    }
}
