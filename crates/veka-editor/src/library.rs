//! The Library tab: the add-ons and plugins of the open project, for `editor.vk`.
//!
//! System functions (`veka_lang`'s list):
//!
//! - `openHub()`: brings Veka forward, with the projects; `""` or what went wrong;
//! - `openLibrary()`: shows the Library of Veka, where packages come from; `""` or what went wrong;
//! - `libraryPackages(root)`: `{ categories, packages: [package], restartNeeded, waiting: [{ name, prefix }], errors: ["…"] }`, a package being
//!   `{ kind: "addon" | "plugin", id, name, version, description, author, license, category, source: "project" |
//!   "library" | "veka", dir, preview, active, permissions: ["files"…], needs: ["veka/sfml ^1.0"…],
//!   pluginKind, loaded }`;
//! - `packageInfo(path)`: a package to install (folder or `.vkaddon` / `.vkplugin`), with `sha256`;
//! - `installPackage(path, root, intoProject)`: installs it in the user's library, or in the project;
//! - `uninstallPackage(dir, root)`: `{ error, instead, also }`, the version the project uses instead (or "")
//!   and what was turned off with it;
//! - `setPackageActive(root, kind, id, version, active)`: writes the project's manifest; gives the ids
//!   deactivated with it (those that need it);
//! - `restartEditor(manifest)`: starts a new editor on that project (the `.vk` then closes this one).
//! - `exportPlan(root)`: what exporting the project as an app takes, for this system: `{ target, name,
//!   addons: [{ id, name, version }], plugins: [{ id, name, version, problem }], errors: ["…"] }`;
//! - `exportApp(root, dest, excluded)`: exports it into the folder `dest` without the plugins of
//!   `excluded` (ids): `{ app, error }` (the app's path, or why it failed). The player is `VekaPlayer` next to the editor
//!   ([`player_path`]).
//!
//! Plugins are loaded when the editor starts, for the project it opens ([`Library::load_plugins`]):
//! activating one asks for a restart, as in Unreal.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use veka::lang::{System, Val};
use veka_project::export::{self, Target};
use veka_project::library::{Source, user_dir};
use veka_project::packages::{self, Package, PackageKind};
use veka_project::{Category, PluginKind, Project};

/// The project the editor loaded the plugins of, when it started.
#[derive(Clone, Debug, Default)]
struct Launched {
    root: PathBuf,
    /// The runtime plugins it activated then (loaded or refused).
    plugins: BTreeSet<String>,
    /// Current manifest, kept separate from the launch snapshot used for restart warnings.
    active: BTreeSet<String>,
    errors: Vec<String>,
}

impl Launched {
    fn allows_panel(&self, root: Option<&Path>, id: &str) -> bool {
        root == Some(self.root.as_path()) && self.plugins.contains(id) && self.active.contains(id)
    }
}

/// The Library's system functions.
#[derive(Debug, Default)]
pub struct Library {
    launched: RefCell<Option<Launched>>,
}

impl Library {
    pub fn new() -> Self {
        // What an uninstall left behind while a plugin was still loaded.
        if let Some(d) = user_dir() {
            packages::clean_removed(&d);
        }
        Self::default()
    }

    /// The project among the editor's launch files: the first `.veka` or folder of a project.
    pub fn launch_project(files: &[PathBuf]) -> Option<Project> {
        files.iter().find_map(|f| {
            if f.extension().is_some_and(|e| e == "veka") || f.is_dir() {
                Project::open(f).ok()
            } else {
                None
            }
        })
    }

    /// Loads the plugins of the project the editor starts on, before the editor shows it: its previews
    /// call them.
    pub fn load_plugins(&self, project: &Project) {
        packages::clean_removed(project.root());
        let report = veka::app::plugins::load_for_project(project);
        *self.launched.borrow_mut() = Some(Launched {
            root: canonical(project.root()),
            plugins: runtime_plugins(project),
            active: project.manifest.plugins.iter().map(|p| p.id.clone()).collect(),
            errors: report.errors,
        });
    }

    fn refresh_active(&self, project: &Project) {
        if let Some(launch) = self.launched.borrow_mut().as_mut()
            && launch.root == canonical(project.root())
        {
            launch.active = project.manifest.plugins.iter().map(|p| p.id.clone()).collect();
        }
    }

    fn packages(&self, root: &Path) -> Result<Val, String> {
        let project = Project::open(root).map_err(|e| e.to_string())?;
        self.refresh_active(&project);
        let running = veka::app::plugins::loaded();
        let loaded: BTreeSet<String> = running.iter().map(|l| l.id.clone()).collect();
        let all = packages::packages(&project);
        // The project moved to another version of a plugin that is loaded.
        let other_version = all.iter().any(|p| {
            packages::is_active(&project, p.kind, &p.id)
                && running.iter().any(|l| {
                    p.kind == PackageKind::Plugin && l.id == p.id && l.version != p.version.to_string()
                })
        });
        let list: Vec<Val> = all
            .into_iter()
            .map(|p| {
                let active = packages::is_active(&project, p.kind, &p.id);
                let is_loaded = loaded.contains(&p.id);
                with(
                    package_val(&p),
                    [
                        ("active", Val::Bool(active)),
                        ("loaded", Val::Bool(is_loaded)),
                        // `packageInfo` computes it, for the sheet that installs a package.
                        ("sha256", Val::from("")),
                    ],
                )
            })
            .collect();
        let launched = self.launched.borrow();
        let here = launched.as_ref().filter(|l| l.root == canonical(project.root()));
        let active = runtime_plugins(&project);
        let resolved = project.resolve_plugins();
        let restart = match here {
            Some(l) => l.plugins != active || other_version,
            // Opened after the start: a restart loads its plugins, unless one is missing (see `errors`).
            None => !active.is_empty() && resolved.is_ok(),
        };
        // The plugins that a restart loads.
        let waiting: Vec<Val> = resolved
            .iter()
            .flatten()
            .filter(|p| restart && p.manifest.kind == PluginKind::Runtime)
            .filter(|p| {
                !running
                    .iter()
                    .any(|l| l.id == p.manifest.id && l.version == p.manifest.version.to_string())
            })
            .map(|p| {
                Val::record([
                    ("name", Val::from(p.manifest.name.as_str())),
                    ("prefix", Val::from(p.manifest.prefix.as_str())),
                ])
            })
            .collect();
        let mut errors: Vec<String> = here.map(|l| l.errors.clone()).unwrap_or_default();
        if let Err(e) = project.resolve_addons() {
            errors.extend(e);
        }
        if let Err(e) = resolved {
            errors.extend(e);
        }
        errors.dedup();
        Ok(Val::record([
            (
                "categories",
                Val::from(Category::ALL.map(|c| Val::from(c.title())).to_vec()),
            ),
            ("packages", Val::from(list)),
            ("restartNeeded", Val::Bool(restart)),
            ("waiting", Val::from(waiting)),
            (
                "errors",
                Val::from(errors.iter().map(|e| Val::from(e.as_str())).collect::<Vec<_>>()),
            ),
        ]))
    }
}

/// The ids of the runtime plugins a project activates (installed or not: a missing one is an error to
/// show, and installing it needs a restart).
fn runtime_plugins(project: &Project) -> BTreeSet<String> {
    let installed = packages::packages(project);
    project
        .manifest
        .plugins
        .iter()
        .filter(|d| {
            installed
                .iter()
                .find(|p| p.kind == PackageKind::Plugin && p.id == d.id)
                .is_none_or(|p| p.plugin_kind.as_deref() == Some("runtime"))
        })
        .map(|d| d.id.clone())
        .collect()
}

fn canonical(p: &Path) -> PathBuf {
    p.canonicalize().unwrap_or_else(|_| p.to_path_buf())
}

fn slash(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn package_val(p: &Package) -> Val {
    let texts = |v: &[String]| Val::from(v.iter().map(|s| Val::from(s.as_str())).collect::<Vec<_>>());
    let needs: Vec<String> = p
        .needs
        .iter()
        .map(|d| format!("{} {}", d.id, d.version))
        .collect();
    Val::record([
        ("kind", Val::from(p.kind.name())),
        ("id", Val::from(p.id.as_str())),
        ("name", Val::from(p.name.as_str())),
        ("version", Val::from(p.version.to_string().as_str())),
        ("description", Val::from(p.description.as_str())),
        ("author", Val::from(p.author.as_str())),
        ("license", Val::from(p.license.as_str())),
        ("category", Val::from(p.category.title())),
        ("source", Val::from(p.source.name())),
        ("dir", Val::from(slash(&p.dir).as_str())),
        (
            "preview",
            Val::from(p.preview.as_deref().map(slash).unwrap_or_default().as_str()),
        ),
        ("permissions", texts(&p.permissions)),
        ("needs", texts(&needs)),
        ("pluginKind", Val::from(p.plugin_kind.as_deref().unwrap_or(""))),
    ])
}

/// `record` with more fields.
fn with<const N: usize>(record: Val, more: [(&str, Val); N]) -> Val {
    let Val::Record(fields) = record else {
        return record;
    };
    let mut f: Vec<(std::rc::Rc<str>, Val)> = fields.to_vec();
    f.extend(more.into_iter().map(|(k, v)| (std::rc::Rc::from(k), v)));
    Val::Record(std::rc::Rc::new(f))
}

impl System for Library {
    fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
        let text = |i: usize| -> Result<String, String> {
            match args.get(i) {
                Some(Val::Str(s)) => Ok(s.to_string()),
                _ => Err(format!("`{name}`: a text expected as argument {}", i + 1)),
            }
        };
        let flag = |i: usize| -> Result<bool, String> {
            match args.get(i) {
                Some(Val::Bool(b)) => Ok(*b),
                _ => Err(format!("`{name}`: a boolean expected as argument {}", i + 1)),
            }
        };
        let r = match name {
            "libraryPackages" => text(0).and_then(|root| self.packages(Path::new(&root))),
            // The panels of the plugins the open file uses: `{ plugin, id, title, place, view }`.
            "pluginPanels" => text(0).map(|code| {
                let launch = self.launched.borrow();
                let panels = veka::app::plugins::panels_for(&code);
                if panels.is_empty() {
                    return Val::from(Vec::<Val>::new());
                }
                let root = text(1)
                    .ok()
                    .filter(|r| !r.is_empty())
                    .map(|r| canonical(Path::new(&r)));
                Val::from(
                    panels
                        .into_iter()
                        .filter(|(p, _)| {
                            launch
                                .as_ref()
                                .is_some_and(|l| l.allows_panel(root.as_deref(), &p.id))
                        })
                        .map(|(p, panel)| {
                            Val::record([
                                ("plugin", Val::from(p.id.as_str())),
                                ("id", Val::from(format!("{}/{}", p.id, panel.id).as_str())),
                                ("title", Val::from(panel.title.as_str())),
                                ("place", Val::from(panel.place.name())),
                                ("view", Val::from(format!("{}.{}", p.prefix, panel.view).as_str())),
                            ])
                        })
                        .collect::<Vec<_>>(),
                )
            }),
            "packageInfo" => text(0).and_then(|path| {
                let (p, sha) = packages::inspect(Path::new(&path))?;
                Ok(with(package_val(&p), [("sha256", Val::from(sha.as_str()))]))
            }),
            "installPackage" => (|| {
                let (path, root, into_project) = (text(0)?, text(1)?, flag(2)?);
                let (base, source) = if into_project {
                    (PathBuf::from(root), Source::Project)
                } else {
                    (user_dir().ok_or("no user library on this system")?, Source::User)
                };
                packages::install(Path::new(&path), &base, source).map(|p| package_val(&p))
            })(),
            "uninstallPackage" => (|| {
                let (dir, root) = (text(0)?, text(1)?);
                let mut project = Project::open(Path::new(&root)).map_err(|e| e.to_string())?;
                let done = packages::uninstall_from(&mut project, Path::new(&dir));
                self.refresh_active(&project);
                let (r, error) = match done {
                    Ok(r) => (r, String::new()),
                    Err(e) => (packages::Uninstalled::default(), e),
                };
                let instead = r.instead.map(|v| v.to_string()).unwrap_or_default();
                let also: Vec<Val> = r.also.iter().map(|s| Val::from(s.as_str())).collect();
                Ok(Val::record([
                    ("error", Val::from(error.as_str())),
                    ("instead", Val::from(instead.as_str())),
                    ("also", Val::from(also)),
                ]))
            })(),
            "setPackageActive" => (|| {
                let (root, kind, id, version, active) = (text(0)?, text(1)?, text(2)?, text(3)?, flag(4)?);
                let kind = PackageKind::from_name(&kind).ok_or("kind is \"addon\" or \"plugin\"")?;
                let version = veka_project::Version::parse(&version).ok_or("a version like \"1.2.0\"")?;
                let mut project = Project::open(Path::new(&root)).map_err(|e| e.to_string())?;
                let also = packages::set_active(&mut project, kind, &id, version, active)?;
                self.refresh_active(&project);
                Ok(Val::from(
                    also.iter().map(|s| Val::from(s.as_str())).collect::<Vec<_>>(),
                ))
            })(),
            "openHub" => Ok(Val::from(open_hub().err().unwrap_or_default())),
            "openLibrary" => Ok(Val::from(open_library().err().unwrap_or_default())),
            "restartEditor" => text(0).and_then(|manifest| restart(&manifest).map(|()| Val::Bool(true))),
            "exportPlan" => text(0).and_then(|root| export_plan(Path::new(&root))),
            "exportApp" => (|| {
                let (root, dest) = (text(0)?, text(1)?);
                let excluded: Vec<String> = match args.get(2) {
                    Some(Val::Array(l)) => l
                        .iter()
                        .filter_map(|v| match v {
                            Val::Str(s) => Some(s.to_string()),
                            _ => None,
                        })
                        .collect(),
                    _ => return Err(format!("`{name}`: a list of ids expected as argument 3")),
                };
                Ok(export_app(Path::new(&root), Path::new(&dest), &excluded))
            })(),
            _ => return None,
        };
        Some(r)
    }
}

/// `VekaPlayer` (`.exe`), next to the editor (`VEKA_PLAYER` when set: tests, a player built elsewhere).
pub fn player_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("VEKA_PLAYER") {
        return Some(PathBuf::from(p));
    }
    let exe = std::env::current_exe().ok()?;
    let name = if cfg!(windows) {
        "VekaPlayer.exe"
    } else {
        "VekaPlayer"
    };
    let dir = exe.parent()?;
    // From `veka editor`: `bin/veka(.exe)` next to it, or `Contents/Resources/bin/veka` in the macOS app.
    let candidates = [
        Some(dir.join(name)),
        dir.parent().map(|d| d.join(name)),
        dir.parent()
            .and_then(Path::parent)
            .map(|d| d.join("MacOS").join(name)),
    ];
    let first = candidates[0].clone();
    candidates.into_iter().flatten().find(|p| p.is_file()).or(first)
}

/// `{ app, error }`: a failed export is shown, not a runtime error (that would replace the editor's view).
fn export_app(root: &Path, dest: &Path, excluded: &[String]) -> Val {
    let r = (|| {
        let project = Project::open(root).map_err(|e| e.to_string())?;
        let target = Target::current().ok_or("no export for this system")?;
        let player =
            player_path().ok_or("the player of Veka was not found: install Veka Editor from Veka")?;
        export::export(&project, dest, target, &player, excluded)
    })();
    let (app, error) = match r {
        Ok(app) => (slash(&app), String::new()),
        Err(e) => (String::new(), e),
    };
    Val::record([
        ("app", Val::from(app.as_str())),
        ("error", Val::from(error.as_str())),
    ])
}

fn export_plan(root: &Path) -> Result<Val, String> {
    let project = Project::open(root).map_err(|e| e.to_string())?;
    let target = Target::current().ok_or("no export for this system")?;
    let plan = export::plan(&project, target);
    let addons: Vec<Val> = plan
        .addons
        .iter()
        .map(|a| {
            Val::record([
                ("id", Val::from(a.manifest.id.as_str())),
                ("name", Val::from(a.manifest.name.as_str())),
                ("version", Val::from(a.manifest.version.to_string().as_str())),
            ])
        })
        .collect();
    let plugins: Vec<Val> = plan
        .plugins
        .iter()
        .map(|p| {
            let m = &p.plugin.manifest;
            Val::record([
                ("id", Val::from(m.id.as_str())),
                ("name", Val::from(m.name.as_str())),
                ("version", Val::from(m.version.to_string().as_str())),
                ("problem", Val::from(p.problem.as_deref().unwrap_or(""))),
            ])
        })
        .collect();
    let errors: Vec<Val> = plan.errors.iter().map(|e| Val::from(e.as_str())).collect();
    Ok(Val::record([
        ("target", Val::from(target.name())),
        (
            "name",
            Val::from(export::file_name(&project.manifest.nom).as_str()),
        ),
        ("addons", Val::from(addons)),
        ("plugins", Val::from(plugins)),
        ("errors", Val::from(errors)),
    ]))
}

/// Brings Veka forward, with the projects.
fn open_hub() -> Result<(), String> {
    veka_install::data_dir()
        .and_then(|data| crate::hub::open_hub(&data).ok())
        .ok_or("Couldn't open Veka. Open it yourself.".into())
}

/// Opens the Library of Veka, through its `veka://` links.
fn open_library() -> Result<(), String> {
    let program = if cfg!(target_os = "macos") {
        "/usr/bin/open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    let opened = std::process::Command::new(program).arg("veka://library").spawn();
    opened
        .map(|_| ())
        .map_err(|_| "Couldn't open Veka. Open its Library page yourself.".into())
}

/// Starts a new editor on `manifest`. `VekaEditor` takes the project as argument; `veka editor` too.
fn restart(manifest: &str) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let is_editor = exe
        .file_stem()
        .is_some_and(|s| s.to_string_lossy().eq_ignore_ascii_case("VekaEditor"));
    // From an app bundle, `open` brings the new window to the front: a program started by another one stays
    // behind the other apps.
    let app = veka_install::update::app_bundle(&exe).filter(|_| cfg!(target_os = "macos") && is_editor);
    let mut cmd = match app {
        Some(app) => {
            let mut open = std::process::Command::new("/usr/bin/open");
            open.args(["-n", "-a"]).arg(app).arg("--args");
            open
        }
        None => std::process::Command::new(&exe),
    };
    if !is_editor {
        cmd.arg("editor");
    }
    cmd.arg(manifest)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("{}: {e}", exe.display()))
}

#[cfg(test)]
#[test]
fn panels_require_an_active_plugin_in_the_launch_project() {
    let mut launch = Launched {
        root: "Showroom".into(),
        plugins: BTreeSet::from(["theminiboss/lyoka".into()]),
        ..Default::default()
    };
    let id = "theminiboss/lyoka";
    let here = Some(Path::new("Showroom"));
    assert!(!launch.allows_panel(here, id));
    launch.active.insert(id.into());
    assert!(launch.allows_panel(here, id));
    assert!(!launch.allows_panel(None, id));
    assert!(!launch.allows_panel(Some(Path::new("Other")), id));
    launch.active.clear();
    assert!(!launch.allows_panel(here, id));
}
