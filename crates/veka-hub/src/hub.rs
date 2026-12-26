//! What Veka does, and the `.vk` system functions its pages use:
//!
//! ```text
//! hubState()                      // projects, editors, parts, installed, release, update… (`Hub::state`)
//! hubOpen(path, editorId)         // "" or what went wrong; editorId "": the project's version
//! hubNew(folder, name, editorId)  // creates the project, then opens it
//! hubSkipEditor()                 // goes on without Veka Editor: the welcome no longer offers it
//! hubNewFolder(path)              // where new projects go from now on
//! hubAdd(path)                    // adds a project to the list without opening it
//! hubForget(path)                 // removes it from the list; its files stay
//! hubReveal(path)                 // shows it in the file manager
//! hubCheck()                      // looks for the latest Release again
//! hubInstall(part)                // downloads and installs it: "editor", "cli" or "sdk"
//! hubAddRust(path)                // adds Veka to the Cargo.toml of a Rust app: `{ name, problem }`
//! hubRemove(part, id)             // removes an installed version; id "": every version of the part
//! hubUpdate()                     // installs the newer Veka, which reopens
//! libraryState()                  // the catalogue and what is installed (`Library::state`)
//! libraryInstall(id)              // a plugin, for the installed versions of Veka Editor it works with
//! libraryAdd(id, path)            // an add-on, into a project
//! libraryAnswer(allow)            // to the permissions an add-on asks for
//! libraryProject(id, path)        // the version of an add-on a project uses
//! libraryRemove(id)               // removes an installed package
//! ```

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use veka::lang::{System, Val};
use veka::ui::{Element, ImageData};
use veka_install::installs::{self, Part, Store};
use veka_install::projects;
use veka_install::releases::{self, Entry, REPO, Release, Version};
use veka_project::{Layout, Project, ProjectError};

use crate::library::Library;
use veka_docs::Documentation;

/// The id of the editor built next to Veka, in a development build.
const DEV: &str = "dev";

/// The view of the Learn page: Veka Documentation.
const DOCS_VIEW: &str = "hub.Documentation";

/// The view of the Symbols tool: the page Veka Editor shows too.
const SYMBOLS_VIEW: &str = "hub.Symbols";

/// How long a project's card says that it is opening, while its editor starts.
const OPENING: Duration = Duration::from_secs(4);

/// How many covers a project without an icon can have (`hub.vk` draws them).
const COVERS: u32 = 6;

/// The file that keeps where new projects go, once another folder than [`default_folder`] is chosen.
const NEW_FOLDER: &str = "new-projects.txt";

/// The file that says that Veka is used without its editor.
const NO_WELCOME: &str = "without-editor";

/// The view of the Icon Creator tool.
const ICONS_VIEW: &str = "hub.IconCreator";

pub(crate) const NO_EDITOR: &str = "Install Veka Editor first.";
const NOT_INSTALLED: &str = "This version isn't installed anymore.";
const MISSING: &str = "The project was moved or deleted.";

/// Starts an editor (its program) on a project.
pub type Launcher = Rc<dyn Fn(&Path, &Path) -> Result<(), String>>;

/// Installs the downloaded setup (first argument, the download folder second) over Veka, which then quits.
pub type Applier = Arc<dyn Fn(&Path, &Path) -> Result<(), String> + Send + Sync>;

/// Where the update of Veka itself stands.
#[derive(Clone, Debug, Default)]
enum Update {
    #[default]
    None,
    Available(Release),
    Downloading(Release),
    Error(Release, String),
}

/// Where the search for the latest Release stands.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Check {
    #[default]
    Idle,
    /// A development build doesn't look for Releases.
    Dev,
    Checking,
    /// For each part, the latest Release that has it for this system.
    Ready(Vec<(Part, Release)>),
    Error(String),
}

#[derive(Clone, Debug, Default)]
enum Install {
    #[default]
    Idle,
    Downloading(Release),
    Installing,
    Error(String),
}

#[derive(Default)]
struct Net {
    check: Check,
    notes: Option<(Version, Entry)>,
    /// One per part, in [`Part::ALL`]'s order.
    installs: [Install; 3],
    update: Update,
}

/// What the worker threads share with the pages.
struct Shared {
    data: PathBuf,
    net: Mutex<Net>,
    /// The project being opened, and since when.
    opening: Mutex<Option<(PathBuf, Instant)>>,
    /// Re-evaluates the views (from any thread).
    refresh: Arc<dyn Fn() + Send + Sync>,
}

impl Shared {
    fn net(&self) -> MutexGuard<'_, Net> {
        self.net.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set_install(&self, part: Part, install: Install) {
        self.net().installs[part as usize] = install;
        (self.refresh)();
    }

    fn downloads(&self) -> PathBuf {
        self.data.join("Downloads")
    }

    fn set_update(&self, update: Update) {
        self.net().update = update;
        (self.refresh)();
    }

    /// Takes in what a check found.
    fn found(&self, check: Check, veka: Option<Release>) {
        {
            let mut net = self.net();
            net.check = check;
            if !matches!(net.update, Update::Downloading(_)) {
                net.update = veka.map_or(Update::None, Update::Available);
            }
        }
        (self.refresh)();
    }

    /// Downloads and installs a part, on a thread.
    fn start_install(self: &Arc<Self>, part: Part, release: Release) {
        if matches!(
            self.net().installs[part as usize],
            Install::Downloading(_) | Install::Installing
        ) {
            return;
        }
        self.set_install(part, Install::Downloading(release.clone()));
        let shared = self.clone();
        std::thread::spawn(move || run_install(&shared, part, &release));
    }
}

/// An editor a project can be opened with.
struct Choice {
    id: String,
    version: String,
    /// Its version, for what works with it.
    veka: veka_project::Version,
    exe: PathBuf,
    dir: PathBuf,
}

/// Veka's state and actions.
#[derive(Clone)]
pub struct Hub {
    shared: Arc<Shared>,
    dev: Option<PathBuf>,
    launcher: Launcher,
    applier: Applier,
    library: Library,
    /// Built when the Learn page is first shown.
    documentation: Rc<OnceCell<Documentation>>,
    /// Loaded when the Symbols tool is first shown.
    symbols_strings: Rc<OnceCell<()>>,
    /// Loaded when Icon Creator is first shown.
    icon_strings: Rc<OnceCell<()>>,
}

impl std::fmt::Debug for Hub {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Hub")
            .field("data", &self.shared.data)
            .finish_non_exhaustive()
    }
}

impl Hub {
    /// Veka's data is in `data` ([`veka_install::data_dir`]).
    pub fn new(data: PathBuf, refresh: impl Fn() + Send + Sync + 'static) -> Self {
        let refresh: Arc<dyn Fn() + Send + Sync> = Arc::new(refresh);
        let library = Library::new(
            veka_project::library::user_dir(),
            data.join("Downloads"),
            refresh.clone(),
        );
        Self {
            library,
            documentation: Rc::default(),
            symbols_strings: Rc::default(),
            icon_strings: Rc::default(),
            shared: Arc::new(Shared {
                data,
                net: Mutex::default(),
                opening: Mutex::default(),
                refresh,
            }),
            dev: None,
            launcher: Rc::new(launch_editor),
            applier: Arc::new(|setup, work| {
                veka_install::update::apply(setup, work)?;
                std::process::exit(0)
            }),
        }
    }

    fn documentation(&self) -> &Documentation {
        self.documentation.get_or_init(Documentation::new)
    }

    /// Shows the wiki of the project at `path` in the documentation; `""`: no project's wiki.
    pub fn wiki(&self, path: &Path) -> Result<(), String> {
        if path.as_os_str().is_empty() {
            if let Some(documentation) = self.documentation.get() {
                documentation.set_project(None);
            }
            return Ok(());
        }
        let project = Project::open(path).map_err(describe)?;
        self.documentation().set_project(Some(project.root()));
        self.documentation().show(veka_docs::WIKI);
        Ok(())
    }

    /// The Library.
    pub fn library(&self) -> &Library {
        &self.library
    }

    /// Uses `library` (tests).
    pub fn with_library(mut self, library: Library) -> Self {
        self.library = library;
        self
    }

    /// Installs Veka's update with `applier` (tests).
    pub fn with_applier(mut self, applier: Applier) -> Self {
        self.applier = applier;
        self
    }

    /// Takes over what an older Veka installed, on a thread: the SDK of its editor becomes a part of its
    /// own, and `bin` points to the veka command.
    pub fn take_over(&self) -> std::thread::JoinHandle<()> {
        let shared = self.shared.clone();
        std::thread::spawn(move || {
            if let Err(e) = installs::keep_sdk(&shared.data) {
                eprintln!("Veka: {e}");
            }
            if let Err(e) = installs::repoint_command(&shared.data) {
                eprintln!("Veka: {e}");
            }
            (shared.refresh)();
        })
    }

    /// The editor built next to Veka, offered after the installed ones.
    pub fn with_dev_editor(mut self, exe: Option<PathBuf>) -> Self {
        self.dev = exe;
        self
    }

    /// Starts editors with `launcher` (tests).
    pub fn with_launcher(mut self, launcher: Launcher) -> Self {
        self.launcher = launcher;
        self
    }

    /// The editors, newest first.
    fn editors(&self) -> Vec<Choice> {
        let mut list: Vec<Choice> = Store::new(&self.shared.data)
            .list()
            .into_iter()
            .map(|e| Choice {
                id: e.id(),
                version: e.version.display(),
                veka: veka_project::Version::new(
                    e.version.major.into(),
                    e.version.minor.into(),
                    e.version.fix.into(),
                ),
                exe: e.exe(),
                dir: e.dir,
            })
            .collect();
        if let Some(exe) = &self.dev {
            list.push(Choice {
                id: DEV.into(),
                version: "Development build".into(),
                veka: veka_project::Version::veka(),
                exe: exe.clone(),
                dir: exe.parent().map(Path::to_path_buf).unwrap_or_default(),
            });
        }
        list
    }

    /// The editor a project opens with: the one it was last opened with, or the newest.
    fn chosen<'a>(&self, editors: &'a [Choice], project: &Path) -> Option<&'a Choice> {
        let pinned = projects::load(&self.shared.data)
            .into_iter()
            .find(|p| projects::same(&p.path, project))
            .and_then(|p| p.editor);
        let of_project = editors.iter().find(|e| Some(&e.id) == pinned.as_ref());
        of_project.or(editors.first())
    }

    /// The version of Veka a project opens with (this one without any editor).
    fn editor_of(&self, project: &Path) -> veka_project::Version {
        self.chosen(&self.editors(), project)
            .map_or_else(veka_project::Version::veka, |e| e.veka)
    }

    /// Opens the project at `path` with the editor `editor`; `""`: the version it was last opened with,
    /// or the newest one if that one is gone or it was never opened.
    pub fn open(&self, path: &Path, editor: &str) -> Result<(), String> {
        if !path.exists() {
            return Err(MISSING.into());
        }
        let project = Project::open(path).map_err(describe)?;
        let file = project.document_path();
        let editors = self.editors();
        let chosen = if editor.is_empty() {
            self.chosen(&editors, file).ok_or(NO_EDITOR)?
        } else {
            editors.iter().find(|e| e.id == editor).ok_or(NOT_INSTALLED)?
        };
        (self.launcher)(&chosen.exe, file)?;
        self.show_opening(file);
        let pin = (chosen.id != DEV).then_some(chosen.id.as_str());
        projects::touch(&self.shared.data, file, &project.manifest.nom, pin)
    }

    /// Says on the project's card that it opens, for the time an editor takes to show.
    fn show_opening(&self, path: &Path) {
        let mut opening = self.shared.opening.lock().unwrap_or_else(PoisonError::into_inner);
        *opening = Some((path.to_path_buf(), Instant::now()));
        let shared = self.shared.clone();
        std::thread::spawn(move || {
            std::thread::sleep(OPENING);
            (shared.refresh)();
        });
    }

    fn is_opening(&self, path: &Path) -> bool {
        let opening = self.shared.opening.lock().unwrap_or_else(PoisonError::into_inner);
        opening
            .as_ref()
            .is_some_and(|(p, since)| projects::same(p, path) && since.elapsed() < OPENING)
    }

    /// Where new projects go: the folder chosen last, or `Veka` in the user's documents.
    pub fn new_folder(&self) -> PathBuf {
        std::fs::read_to_string(self.shared.data.join(NEW_FOLDER))
            .ok()
            .map(|text| PathBuf::from(text.trim()))
            .filter(|folder| folder.is_dir())
            .unwrap_or_else(default_folder)
    }

    /// Adds Veka to the Rust app of `folder`, on the tag of the latest Release, and answers its name.
    pub fn add_to_rust(&self, folder: &Path) -> Result<String, String> {
        let tag = match &self.shared.net().check {
            Check::Ready(found) => newest(found).map(|r| r.tag.clone()),
            _ => None,
        };
        crate::rust_app::add_veka(folder, &repository(), tag.as_deref())
    }

    /// Creates the next projects in `folder`.
    pub fn set_new_folder(&self, folder: &Path) -> Result<(), String> {
        let file = self.shared.data.join(NEW_FOLDER);
        std::fs::create_dir_all(&self.shared.data)
            .and_then(|()| std::fs::write(&file, folder.to_string_lossy().as_bytes()))
            .map_err(|e| format!("{}: {e}", file.display()))
    }

    /// Goes on without the editor, which is still in the settings.
    pub fn skip_editor(&self) -> Result<(), String> {
        let file = self.shared.data.join(NO_WELCOME);
        std::fs::create_dir_all(&self.shared.data)
            .and_then(|()| std::fs::write(&file, ""))
            .map_err(|e| format!("{}: {e}", file.display()))
    }

    /// Adds the project at `path` to the list.
    pub fn add(&self, path: &Path) -> Result<(), String> {
        let project = Project::open(path).map_err(describe)?;
        projects::touch(
            &self.shared.data,
            project.document_path(),
            &project.manifest.nom,
            None,
        )
    }

    /// Creates the project `name` in `folder` and opens it. It stays in the list if no editor can.
    pub fn create(&self, folder: &Path, name: &str, editor: &str) -> Result<(), String> {
        let project = Project::create(folder, name, Layout::native()).map_err(describe)?;
        // As the editor's "New project": it opens in Design.
        let _ = std::fs::write(project.root().join(".veka-editor"), "design\n");
        let file = project.document_path();
        projects::touch(&self.shared.data, file, &project.manifest.nom, None)?;
        // Without an editor, the project is there for the veka command, or for another code editor.
        if self.editors().is_empty() {
            return Ok(());
        }
        self.open(file, editor)
    }

    /// Removes the project from the list; its files stay.
    pub fn forget(&self, path: &Path) -> Result<(), String> {
        projects::forget(&self.shared.data, path)
    }

    /// Removes an installed version of a part.
    pub fn remove(&self, part: Part, id: &str) -> Result<(), String> {
        Store::of(&self.shared.data, part).remove(id)
    }

    /// Removes every installed version of a part.
    pub fn remove_all(&self, part: Part) -> Result<(), String> {
        let store = Store::of(&self.shared.data, part);
        store.list().iter().try_for_each(|i| store.remove(&i.id()))
    }

    /// Sets where the search stands (tests use it for each state).
    pub fn set_release(&self, check: Check) {
        self.shared.net().check = check;
        (self.shared.refresh)();
    }

    /// Takes in what a check found: the latest Release of each part, and a Veka newer than this one.
    pub fn found(&self, latest: Check, veka: Option<Release>) {
        self.shared.found(latest, veka);
    }

    /// Looks for the latest Release and a newer Veka, on a thread.
    pub fn check(&self) {
        if Version::current().is_none() {
            return self.set_release(Check::Dev);
        }
        if self.shared.net().check == Check::Checking {
            return;
        }
        self.set_release(Check::Checking);
        let shared = self.shared.clone();
        std::thread::spawn(move || {
            let (latest, veka) = match releases::fetch() {
                Ok(json) => (latest_parts(&json), newer_veka(&json)),
                Err(e) => (Check::Error(e), None),
            };
            let notes = match &latest {
                Check::Ready(parts) => {
                    newest(parts).and_then(|r| releases::changelog(r).ok().map(|n| (r.version, n)))
                }
                _ => None,
            };
            shared.net().notes = notes;
            shared.found(latest, veka);
        });
    }

    /// Downloads and installs the latest version of `part`, on a thread.
    pub fn install(&self, part: Part) {
        let release = match &self.shared.net().check {
            Check::Ready(parts) => latest_of(parts, part).cloned(),
            _ => None,
        };
        if let Some(release) = release {
            self.shared.start_install(part, release);
        }
    }

    /// [`Hub::install`] of `release`, on this thread.
    pub fn install_now(&self, part: Part, release: &Release) {
        run_install(&self.shared, part, release);
    }

    /// Offers `veka`, a newer Veka.
    pub fn set_update(&self, veka: Option<Release>) {
        self.shared
            .set_update(veka.map_or(Update::None, Update::Available));
    }

    /// Downloads the newer Veka and installs it over this one, on a thread.
    pub fn update(&self) {
        let release = match &self.shared.net().update {
            Update::Available(r) | Update::Error(r, _) => r.clone(),
            _ => return,
        };
        self.shared.set_update(Update::Downloading(release.clone()));
        let (shared, applier) = (self.shared.clone(), self.applier.clone());
        std::thread::spawn(move || run_update(&shared, &applier, &release));
    }

    /// [`Hub::update`] of `release`, on this thread.
    pub fn update_now(&self, release: &Release) {
        run_update(&self.shared, &self.applier, release);
    }

    /// `hubState()`.
    pub fn state(&self) -> Val {
        let editors = self.editors();
        let now = projects::now();
        let projects: Vec<Val> = projects::load(&self.shared.data)
            .into_iter()
            .map(|p| {
                let pinned = editors.iter().find(|e| Some(&e.id) == p.editor.as_ref());
                let chosen = pinned.or(editors.first());
                // The version it used, when that one is gone.
                let removed = match (&p.editor, pinned) {
                    (Some(id), None) => Version::from_id(id).map_or_else(|| id.clone(), |v| v.display()),
                    _ => String::new(),
                };
                let path = p.path.to_string_lossy().replace('\\', "/");
                let folder = path.rsplit_once('/').map_or("", |(f, _)| f);
                Val::record([
                    ("name", Val::from(p.name.as_str())),
                    ("path", Val::from(path.as_str())),
                    ("folder", Val::from(folder)),
                    ("missing", Val::Bool(!p.path.exists())),
                    ("hasIcon", Val::Bool(icon(&p.path).is_some())),
                    ("icon", icon(&p.path).map_or_else(|| Val::from(""), Val::Image)),
                    ("letter", Val::from(first_letter(&p.name))),
                    ("cover", Val::Int(cover(&p.name).into())),
                    ("opening", Val::Bool(self.is_opening(&p.path))),
                    ("editor", Val::from(chosen.map_or("", |e| &e.id))),
                    ("version", Val::from(chosen.map_or("", |e| &e.version))),
                    ("removed", Val::from(removed.as_str())),
                    ("hours", Val::Int((now.saturating_sub(p.opened) / 3600) as i64)),
                ])
            })
            .collect();
        let newest_editor = editors.first().map(|e| e.id.clone());
        // What a project can be opened with.
        let choices: Vec<Val> = editors
            .iter()
            .map(|e| {
                Val::record([
                    ("id", Val::from(e.id.as_str())),
                    ("version", Val::from(e.version.as_str())),
                    ("dev", Val::Bool(e.id == DEV)),
                ])
            })
            .collect();

        let of_editor = editors.iter().map(|e| {
            let newest = editors.len() > 1 && Some(&e.id) == newest_editor.as_ref() && e.id != DEV;
            let dir = e.dir.as_path();
            installed_val(Part::Editor, &e.id, &e.version, dir, newest, e.id == DEV)
        });
        let of_others = [Part::Cli, Part::Sdk].into_iter().flat_map(|part| {
            let list = Store::of(&self.shared.data, part).list();
            let several = list.len() > 1;
            list.into_iter().enumerate().map(move |(n, i)| {
                let newest = several && n == 0;
                installed_val(part, &i.id(), &i.version.display(), &i.dir, newest, false)
            })
        });
        let all: Vec<Val> = of_editor.chain(of_others).collect();

        let net = self.shared.net();
        let none = Vec::new();
        let (state, found, message) = match &net.check {
            Check::Idle => ("idle", &none, ""),
            Check::Dev => ("dev", &none, ""),
            Check::Checking => ("checking", &none, ""),
            Check::Ready(parts) => ("ready", parts, ""),
            Check::Error(m) => ("error", &none, m.as_str()),
        };
        let release = newest(found);
        let release_val = Val::record([
            ("state", Val::from(state)),
            (
                "version",
                Val::from(release.map_or_else(String::new, Release::display)),
            ),
            ("stable", Val::Bool(release.is_some_and(|r| r.stable))),
            ("message", Val::from(message)),
        ]);
        let notes = match (&net.notes, release) {
            (Some((version, entry)), Some(r)) if *version == r.version => Some(entry),
            _ => None,
        };
        let sections: Vec<Val> = notes
            .into_iter()
            .flat_map(|n| &n.sections)
            .map(|(kind, points)| {
                let points: Vec<Val> = points.iter().map(|p| Val::from(p.as_str())).collect();
                Val::record([("kind", Val::from(kind.as_str())), ("points", Val::from(points))])
            })
            .collect();
        let notes = Val::record([
            ("title", Val::from(notes.map_or("", |n| &n.title))),
            ("sections", Val::from(sections)),
        ]);
        let parts: Vec<Val> = Part::ALL
            .into_iter()
            .map(|part| {
                let latest = latest_of(found, part);
                let has = Store::of(&self.shared.data, part).list();
                let (state, progress, message) = match &net.installs[part as usize] {
                    Install::Idle => ("idle", 0.0, ""),
                    Install::Downloading(r) => {
                        let got = std::fs::metadata(self.shared.downloads().join(&r.asset_name))
                            .map_or(0, |m| m.len());
                        let progress = if r.asset_size > 0 {
                            (got as f64 / r.asset_size as f64).min(1.0)
                        } else {
                            0.0
                        };
                        ("downloading", progress, "")
                    }
                    Install::Installing => ("installing", 1.0, ""),
                    Install::Error(m) => ("error", 0.0, m.as_str()),
                };
                Val::record([
                    ("id", Val::from(part.id())),
                    (
                        "size",
                        Val::from(latest.map_or_else(String::new, |r| megabytes(r.asset_size))),
                    ),
                    ("available", Val::Bool(latest.is_some())),
                    (
                        "installed",
                        Val::Bool(latest.is_some_and(|r| has.iter().any(|i| i.version == r.version))),
                    ),
                    ("has", Val::Bool(!has.is_empty())),
                    ("state", Val::from(state)),
                    ("progress", Val::Float(progress)),
                    ("message", Val::from(message)),
                ])
            })
            .collect();
        let rust = cargo_line(release.map(|r| r.tag.as_str()));
        let update = match &net.update {
            Update::None => ("none", String::new(), ""),
            Update::Available(r) => ("available", r.display(), ""),
            Update::Downloading(r) => ("downloading", r.display(), ""),
            Update::Error(r, m) => ("error", r.display(), m.as_str()),
        };
        let update = Val::record([
            ("state", Val::from(update.0)),
            ("version", Val::from(update.1)),
            ("message", Val::from(update.2)),
        ]);
        let folder = self.new_folder();
        let new = Val::record([
            ("folder", Val::from(folder.to_string_lossy().as_ref())),
            ("shown", Val::from(shown_folder(&folder))),
            ("name", Val::from(free_name(&folder))),
        ]);
        // The welcome offers the editor, to who has nothing yet and didn't choose to go without it.
        let welcome = editors.is_empty()
            && projects.is_empty()
            && !self.shared.data.join(NO_WELCOME).exists()
            && Part::ALL
                .iter()
                .all(|part| Store::of(&self.shared.data, *part).list().is_empty());
        Val::record([
            ("welcome", Val::Bool(welcome)),
            ("projects", Val::from(projects)),
            ("new", new),
            ("editors", Val::from(choices)),
            ("parts", Val::from(parts)),
            ("installed", Val::from(all)),
            ("release", release_val),
            ("notes", notes),
            ("rust", Val::from(rust)),
            ("update", update),
            (
                "releasesPage",
                Val::from(format!("https://github.com/{REPO}/releases")),
            ),
        ])
    }
}

impl System for Hub {
    fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
        let text = |i: usize| match args.get(i) {
            Some(Val::Str(s)) => s.to_string(),
            _ => String::new(),
        };
        // An action answers "" or what went wrong, for the page to show.
        let said = |r: Result<(), String>| Val::from(r.err().unwrap_or_default());
        // One that changes the projects or the versions shows them again: no state of the page tells it to.
        let changed = |r: Result<(), String>| {
            (self.shared.refresh)();
            said(r)
        };
        Some(Ok(match name {
            "appVersion" => Val::from(veka::version::display()),
            // The mark of the opening, in the executable.
            "loadImage" if text(0) == "veka:mark" => {
                return Some(mark().map(Val::Image));
            }
            "hubState" => self.state(),
            "hubOpen" => changed(self.open(Path::new(&text(0)), &text(1))),
            "hubNew" => changed(self.create(Path::new(&text(0)), &text(1), &text(2))),
            "hubAdd" => changed(self.add(Path::new(&text(0)))),
            "hubForget" => changed(self.forget(Path::new(&text(0)))),
            "hubSkipEditor" => changed(self.skip_editor()),
            "hubNewFolder" => changed(self.set_new_folder(Path::new(&text(0)))),
            "hubReveal" => said(reveal(Path::new(&text(0)))),
            "hubWiki" => said(self.wiki(Path::new(&text(0)))),
            "hubAddRust" => {
                let (name, problem) = match self.add_to_rust(Path::new(&text(0))) {
                    Ok(name) => (name, String::new()),
                    Err(e) => (String::new(), e),
                };
                Val::record([
                    ("name", Val::from(name.as_str())),
                    ("problem", Val::from(problem.as_str())),
                ])
            }
            "hubRemove" => match Part::from_id(&text(0)) {
                Some(part) if text(1).is_empty() => changed(self.remove_all(part)),
                Some(part) => changed(self.remove(part, &text(1))),
                None => return Some(Err(format!("unknown part `{}`", text(0)))),
            },
            "hubCheck" => {
                self.check();
                Val::Bool(true)
            }
            "hubInstall" => match Part::from_id(&text(0)) {
                Some(part) => {
                    self.install(part);
                    Val::Bool(true)
                }
                None => return Some(Err(format!("unknown part `{}`", text(0)))),
            },
            "hubUpdate" => {
                self.update();
                Val::Bool(true)
            }
            "hubLink" => Val::from(crate::linked_package(&text(0)).unwrap_or_default()),
            "libraryState" => {
                let editors: Vec<_> = self.editors().into_iter().map(|e| (e.veka, e.version)).collect();
                self.library.state(&editors)
            }
            "libraryRefresh" => {
                self.library.refresh();
                Val::Bool(true)
            }
            "libraryInstall" => {
                let editors = self.editors().iter().map(|e| e.veka).collect();
                self.library.install(&text(0), editors);
                Val::Bool(true)
            }
            "libraryAdd" => {
                let project = text(1);
                self.library
                    .add(&text(0), Path::new(&project), self.editor_of(Path::new(&project)));
                Val::Bool(true)
            }
            "libraryAnswer" => {
                self.library.answer(matches!(args.first(), Some(Val::Bool(true))));
                Val::Bool(true)
            }
            "libraryProject" => {
                let project = text(1);
                let project = Path::new(&project);
                self.library
                    .in_project(&text(0), project, self.editor_of(project))
            }
            "libraryRemove" => said(self.library.remove(&text(0))),
            _ => return None,
        }))
    }

    fn view_in(
        &self,
        name: &str,
        _args: &[(Option<String>, Val)],
        _children: Vec<Element>,
        _source_dir: Option<&Path>,
    ) -> Option<Result<Element, String>> {
        Some(Ok(match name {
            DOCS_VIEW => self.documentation().program().view("Embedded"),
            SYMBOLS_VIEW => {
                self.symbols_strings.get_or_init(veka_symbols_view::load_strings);
                veka_symbols_view::page()
            }
            ICONS_VIEW => {
                self.icon_strings.get_or_init(veka_icon::load_strings);
                let recent = projects::load(&self.shared.data)
                    .into_iter()
                    .filter(|p| p.path.exists())
                    .map(|p| (p.name, p.path))
                    .collect();
                veka_icon::page(recent)
            }
            _ => return None,
        }))
    }
}

/// The user's home folder.
fn home() -> Option<PathBuf> {
    let name = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// `Veka` in the user's documents (those of OneDrive when Windows keeps them there).
fn default_folder() -> PathBuf {
    let synced = std::env::var_os("OneDrive")
        .filter(|_| cfg!(windows))
        .map(|d| PathBuf::from(d).join("Documents"))
        .filter(|d| d.is_dir());
    synced
        .or_else(|| home().map(|h| h.join("Documents")))
        .unwrap_or_else(std::env::temp_dir)
        .join("Veka")
}

/// A folder as a person names it: from the home folder when it is in it (`Documents/Veka`).
fn shown_folder(folder: &Path) -> String {
    let short = home().and_then(|h| folder.strip_prefix(h).ok().map(Path::to_path_buf));
    short
        .unwrap_or_else(|| folder.to_path_buf())
        .display()
        .to_string()
}

/// A name no project of `folder` has.
fn free_name(folder: &Path) -> String {
    let taken = |name: &str| folder.join(name).exists() || folder.join(format!("{name}.veka")).exists();
    std::iter::once("MyApp".to_string())
        .chain((2..).map(|n| format!("MyApp{n}")))
        .find(|name| !taken(name))
        .expect("a free name")
}

fn first_letter(name: &str) -> String {
    name.chars()
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().collect())
}

/// The cover of a project without an icon, always the same for a name.
fn cover(name: &str) -> u32 {
    name.chars()
        .fold(0u32, |n, c| n.wrapping_mul(31).wrapping_add(c.into()))
        % COVERS
}

/// What a project's file and its icon were when the icon was read: read again only once they change.
type Stamp = (Option<SystemTime>, Option<SystemTime>);

/// The icon read for each project, with the file it comes from.
type Icons = HashMap<PathBuf, (Stamp, PathBuf, Option<ImageData>)>;

/// The icon of a project, when it has one that can be drawn.
fn icon(project: &Path) -> Option<ImageData> {
    thread_local! {
        static ICONS: RefCell<Icons> = RefCell::default();
    }
    // A project is a folder on macOS: its manifest is what changes.
    let manifest = if project.is_dir() {
        project.join("projet.veka")
    } else {
        project.to_path_buf()
    };
    let changed = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    let known = ICONS.with_borrow(|icons| {
        icons
            .get(project)
            .filter(|(stamp, file, _)| *stamp == (changed(&manifest), changed(file)))
            .map(|(_, _, icon)| icon.clone())
    });
    if let Some(icon) = known {
        return icon;
    }
    let file = Project::open(project)
        .ok()
        .and_then(|p| p.manifest.icone.as_ref().map(|i| p.resolve(i)))
        .unwrap_or_default();
    let icon = std::fs::read(&file)
        .ok()
        .and_then(|bytes| ImageData::decode(&bytes).ok());
    let entry = ((changed(&manifest), changed(&file)), file, icon.clone());
    ICONS.with_borrow_mut(|icons| icons.insert(project.to_path_buf(), entry));
    icon
}

/// The latest Release of each part for this system (a stable Veka only looks at stable Releases).
fn latest_parts(json: &serde_json::Value) -> Check {
    if Part::Editor.asset_suffix().is_none() {
        return Check::Error("There is nothing to download for this system.".into());
    }
    let stable = veka::version::is_stable();
    Check::Ready(
        Part::ALL
            .into_iter()
            .filter_map(|part| Some((part, releases::latest(json, part.asset_suffix()?, stable)?)))
            .collect(),
    )
}

fn latest_of(parts: &[(Part, Release)], part: Part) -> Option<&Release> {
    parts.iter().find(|(p, _)| *p == part).map(|(_, r)| r)
}

/// The newest Release among those of the parts: its version and notes head the Settings page.
fn newest(parts: &[(Part, Release)]) -> Option<&Release> {
    parts.iter().map(|(_, r)| r).max_by_key(|r| r.version)
}

/// Where Cargo gets Veka.
fn repository() -> String {
    format!("https://github.com/{REPO}")
}

/// What a Rust app writes in its `Cargo.toml` to use Veka, on the tag of a Release when one is known.
fn cargo_line(tag: Option<&str>) -> String {
    let tag = tag.map_or_else(String::new, |t| format!(", tag = \"{t}\""));
    format!("veka = {{ git = \"{}\"{tag} }}", repository())
}

/// One installed version, for the Settings page.
fn installed_val(part: Part, id: &str, version: &str, dir: &Path, newest: bool, dev: bool) -> Val {
    Val::record([
        ("part", Val::from(part.id())),
        ("id", Val::from(id)),
        ("version", Val::from(version)),
        ("folder", Val::from(dir.to_string_lossy().as_ref())),
        ("newest", Val::Bool(newest)),
        ("dev", Val::Bool(dev)),
    ])
}

/// A Veka newer than this one.
fn newer_veka(json: &serde_json::Value) -> Option<Release> {
    releases::newer(
        json,
        releases::installer_suffix()?,
        &Version::current()?,
        veka::version::is_stable(),
    )
}

/// Downloads the file of `release` into Veka's download folder and checks its sum.
fn fetch_into_downloads(shared: &Shared, release: &Release) -> Result<PathBuf, String> {
    let dir = shared.downloads();
    let file = dir.join(&release.asset_name);
    let _ = std::fs::remove_file(&file);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    releases::download(release, &file)?;
    Ok(file)
}

fn run_update(shared: &Shared, applier: &Applier, release: &Release) {
    shared.set_update(Update::Downloading(release.clone()));
    let done = fetch_into_downloads(shared, release).and_then(|file| applier(&file, &shared.downloads()));
    shared.set_update(match done {
        Ok(()) => Update::None,
        Err(e) => Update::Error(release.clone(), e),
    });
}

fn run_install(shared: &Arc<Shared>, part: Part, release: &Release) {
    let file = shared.downloads().join(&release.asset_name);
    shared.set_install(part, Install::Downloading(release.clone()));
    // The progress bar follows the size of the file.
    let ticker = shared.clone();
    std::thread::spawn(move || {
        while matches!(ticker.net().installs[part as usize], Install::Downloading(_)) {
            std::thread::sleep(Duration::from_millis(200));
            (ticker.refresh)();
        }
    });
    let done = fetch_into_downloads(shared, release).and_then(|file| {
        shared.set_install(part, Install::Installing);
        Store::of(&shared.data, part)
            .install(&file, release.version, None)
            .map(|_| ())
    });
    let _ = std::fs::remove_file(&file);
    shared.set_install(
        part,
        match done {
            Ok(()) => Install::Idle,
            Err(e) => Install::Error(e),
        },
    );
}

/// A project error, in the interface's language (English).
pub(crate) fn describe(e: ProjectError) -> String {
    match e {
        ProjectError::Io(e) => e.to_string(),
        ProjectError::NotAProject(p) => format!("{} isn't a Veka project.", p.display()),
        ProjectError::Manifest(_) => "The project's .veka file has errors.".into(),
        ProjectError::BadName(n) => format!("“{n}” can't be the name of a project."),
        ProjectError::AlreadyExists(p) => format!("{} already exists.", p.display()),
    }
}

fn megabytes(bytes: u64) -> String {
    if bytes == 0 {
        String::new()
    } else {
        format!("{} MB", bytes.div_ceil(1_000_000))
    }
}

/// Veka's mark, decoded once.
fn mark() -> Result<veka::graphics::Image, String> {
    static MARK: std::sync::OnceLock<Result<veka::graphics::Image, String>> = std::sync::OnceLock::new();
    MARK.get_or_init(|| {
        veka::graphics::Image::decode(include_bytes!("../../../site/assets/img/mark-color.png"))
    })
    .clone()
}

/// Starts the editor `exe` on `project`, in its own process.
pub fn launch_editor(exe: &Path, project: &Path) -> Result<(), String> {
    // From an app bundle, `open` brings the editor's window to the front.
    let app = veka_install::update::app_bundle(exe).filter(|_| cfg!(target_os = "macos"));
    let mut command = match app {
        Some(app) => {
            let mut c = Command::new("/usr/bin/open");
            c.args(["-n", "-a"]).arg(app).arg("--args");
            c
        }
        None => Command::new(exe),
    };
    command
        .arg(project)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("{}: {e}", exe.display()))
}

/// Shows `path` in Explorer or the Finder (elsewhere: opens its folder).
fn reveal(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err(MISSING.into());
    }
    #[cfg(windows)]
    let mut command = {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new("explorer");
        c.raw_arg(format!(
            "/select,\"{}\"",
            path.to_string_lossy().replace('/', "\\")
        ));
        c
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut c = Command::new("/usr/bin/open");
        c.arg("-R").arg(path);
        c
    };
    #[cfg(not(any(windows, target_os = "macos")))]
    let mut command = {
        let mut c = Command::new("xdg-open");
        c.arg(path.parent().unwrap_or(path));
        c
    };
    command.spawn().map(|_| ()).map_err(|e| e.to_string())
}
