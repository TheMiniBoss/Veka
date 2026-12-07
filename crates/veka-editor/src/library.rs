//! The Library tab: the add-ons and plugins of the open project, for `editor.vk`.
//!
//! System functions (`veka_lang`'s list):
//!
//! - `libraryPackages(root)`: `{ packages: [package], restartNeeded, errors: ["…"] }`, a package being
//!   `{ kind: "addon" | "plugin", id, name, version, description, author, license, source: "project" |
//!   "library" | "veka", dir, preview, active, permissions: ["files"…], needs: ["veka/sfml ^1.0"…],
//!   pluginKind, loaded }`;
//! - `packageInfo(path)`: a package to install (folder or `.vkaddon` / `.vkplugin`), with `sha256`;
//! - `installPackage(path, root, intoProject)`: installs it in the user's library, or in the project;
//! - `uninstallPackage(dir)`;
//! - `setPackageActive(root, kind, id, version, active)`: writes the project's manifest; gives the ids
//!   deactivated with it (those that need it);
//! - `restartEditor(manifest)`: starts a new editor on that project (the `.vk` then closes this one).
//!
//! Plugins are loaded when the editor starts, for the project it opens ([`Library::load_launch_project`]):
//! activating one asks for a restart, as in Unreal.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use veka::lang::{System, Val};
use veka_project::Project;
use veka_project::library::{Source, user_dir};
use veka_project::packages::{self, Package, PackageKind};

/// The project the editor loaded the plugins of, when it started.
#[derive(Clone, Debug, Default)]
struct Launched {
    root: PathBuf,
    /// The runtime plugins it activated then (loaded or refused).
    plugins: BTreeSet<String>,
    errors: Vec<String>,
}

/// The Library's system functions.
#[derive(Debug, Default)]
pub struct Library {
    launched: RefCell<Option<Launched>>,
}

impl Library {
    pub fn new() -> Self {
        Self::default()
    }

    /// Loads the plugins of the project among the editor's launch files (the first `.veka` or folder of a
    /// project): before the window opens, so its previews can call them.
    pub fn load_launch_project(&self, files: &[PathBuf]) {
        let Some(project) = files.iter().find_map(|f| {
            if f.extension().is_some_and(|e| e == "veka") || f.is_dir() {
                Project::open(f).ok()
            } else {
                None
            }
        }) else {
            return;
        };
        let report = veka::app::plugins::load_for_project(&project);
        *self.launched.borrow_mut() = Some(Launched {
            root: canonical(project.root()),
            plugins: runtime_plugins(&project),
            errors: report.errors,
        });
    }

    fn packages(&self, root: &Path) -> Result<Val, String> {
        let project = Project::open(root).map_err(|e| e.to_string())?;
        let loaded: BTreeSet<String> = veka::app::plugins::loaded().into_iter().map(|l| l.id).collect();
        let list: Vec<Val> = packages::packages(&project)
            .into_iter()
            .map(|p| {
                let active = packages::is_active(&project, p.kind, &p.id);
                let is_loaded = loaded.contains(&p.id);
                with(
                    package_val(&p),
                    [("active", Val::Bool(active)), ("loaded", Val::Bool(is_loaded))],
                )
            })
            .collect();
        let launched = self.launched.borrow();
        let here = launched.as_ref().filter(|l| l.root == canonical(project.root()));
        let active = runtime_plugins(&project);
        let restart = match here {
            Some(l) => l.plugins != active,
            None => !active.is_empty(),
        };
        let mut errors: Vec<String> = here.map(|l| l.errors.clone()).unwrap_or_default();
        if let Err(e) = project.resolve_addons() {
            errors.extend(e);
        }
        if let Err(e) = project.resolve_plugins() {
            errors.extend(e);
        }
        errors.dedup();
        Ok(Val::record([
            ("packages", Val::from(list)),
            ("restartNeeded", Val::Bool(restart)),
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
            "uninstallPackage" => {
                text(0).and_then(|dir| packages::uninstall(Path::new(&dir)).map(|()| Val::Bool(true)))
            }
            "setPackageActive" => (|| {
                let (root, kind, id, version, active) = (text(0)?, text(1)?, text(2)?, text(3)?, flag(4)?);
                let kind = PackageKind::from_name(&kind).ok_or("kind is \"addon\" or \"plugin\"")?;
                let version = veka_project::Version::parse(&version).ok_or("a version like \"1.2.0\"")?;
                let mut project = Project::open(Path::new(&root)).map_err(|e| e.to_string())?;
                let also = packages::set_active(&mut project, kind, &id, version, active)?;
                Ok(Val::from(
                    also.iter().map(|s| Val::from(s.as_str())).collect::<Vec<_>>(),
                ))
            })(),
            "restartEditor" => text(0).and_then(|manifest| restart(&manifest).map(|()| Val::Bool(true))),
            _ => return None,
        };
        Some(r)
    }
}

/// Starts a new editor on `manifest`. `VekaEditor` takes the project as argument; `veka editor` too.
fn restart(manifest: &str) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let is_editor = exe
        .file_stem()
        .is_some_and(|s| s.to_string_lossy().eq_ignore_ascii_case("VekaEditor"));
    let mut cmd = std::process::Command::new(&exe);
    if !is_editor {
        cmd.arg("editor");
    }
    cmd.arg(manifest)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("{}: {e}", exe.display()))
}
