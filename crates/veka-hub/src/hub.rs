//! What Veka does, and the `.vk` system functions its pages use:
//!
//! ```text
//! hubState()                      // projects, editors, release, notes, install (see `Hub::state`)
//! hubOpen(path, editorId)         // "" or what went wrong; editorId "": the project's version
//! hubNew(folder, name, editorId)  // creates the project, then opens it
//! hubAdd(path)                    // adds a project to the list without opening it
//! hubForget(path)                 // removes it from the list; its files stay
//! hubReveal(path)                 // shows it in the file manager
//! hubCheck()                      // looks for the latest editor again
//! hubInstall()                    // downloads and installs it
//! hubRemove(editorId)             // removes an installed version
//! ```

use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use veka::lang::{System, Val};
use veka_install::editors::Store;
use veka_install::projects;
use veka_install::releases::{self, Entry, REPO, Release, Version};
use veka_project::{Layout, Project, ProjectError};

/// The id of the editor built next to Veka, in a development build.
const DEV: &str = "dev";

pub(crate) const NO_EDITOR: &str = "Install Veka Editor first, on the Installs page.";
const NOT_INSTALLED: &str = "This version isn't installed anymore.";
const MISSING: &str = "The project was moved or deleted.";

/// Starts an editor (its program) on a project.
pub type Launcher = Rc<dyn Fn(&Path, &Path) -> Result<(), String>>;

/// Where the search for the latest editor stands.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Check {
    #[default]
    Idle,
    /// A development build doesn't look for Releases.
    Dev,
    Checking,
    /// The latest Release that has an editor for this system, if any.
    Ready(Option<Release>),
    Error(String),
}

#[derive(Clone, Debug, Default)]
enum Install {
    #[default]
    Idle,
    Downloading(Release),
    Installing(Release),
    Error(String),
}

#[derive(Default)]
struct Net {
    check: Check,
    notes: Option<(Version, Entry)>,
    install: Install,
}

/// What the worker threads share with the pages.
struct Shared {
    data: PathBuf,
    net: Mutex<Net>,
    /// Re-evaluates the views (from any thread).
    refresh: Box<dyn Fn() + Send + Sync>,
}

impl Shared {
    fn net(&self) -> MutexGuard<'_, Net> {
        self.net.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set_install(&self, install: Install) {
        self.net().install = install;
        (self.refresh)();
    }

    fn downloads(&self) -> PathBuf {
        self.data.join("Downloads")
    }
}

/// An editor a project can be opened with.
struct Choice {
    id: String,
    version: String,
    exe: PathBuf,
    dir: PathBuf,
}

/// Veka's state and actions.
#[derive(Clone)]
pub struct Hub {
    shared: Arc<Shared>,
    dev: Option<PathBuf>,
    launcher: Launcher,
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
        Self {
            shared: Arc::new(Shared {
                data,
                net: Mutex::default(),
                refresh: Box::new(refresh),
            }),
            dev: None,
            launcher: Rc::new(launch_editor),
        }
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
                exe: e.exe(),
                dir: e.dir,
            })
            .collect();
        if let Some(exe) = &self.dev {
            list.push(Choice {
                id: DEV.into(),
                version: "Development build".into(),
                exe: exe.clone(),
                dir: exe.parent().map(Path::to_path_buf).unwrap_or_default(),
            });
        }
        list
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
            let pinned = projects::load(&self.shared.data)
                .into_iter()
                .find(|p| projects::same(&p.path, file))
                .and_then(|p| p.editor);
            editors
                .iter()
                .find(|e| Some(&e.id) == pinned.as_ref())
                .or(editors.first())
                .ok_or(NO_EDITOR)?
        } else {
            editors.iter().find(|e| e.id == editor).ok_or(NOT_INSTALLED)?
        };
        (self.launcher)(&chosen.exe, file)?;
        let pin = (chosen.id != DEV).then_some(chosen.id.as_str());
        projects::touch(&self.shared.data, file, &project.manifest.nom, pin)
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
        self.open(file, editor)
    }

    /// Removes the project from the list; its files stay.
    pub fn forget(&self, path: &Path) -> Result<(), String> {
        projects::forget(&self.shared.data, path)
    }

    /// Removes an installed version of the editor.
    pub fn remove(&self, id: &str) -> Result<(), String> {
        Store::new(&self.shared.data).remove(id)
    }

    /// Sets where the search stands (tests use it for each state).
    pub fn set_release(&self, check: Check) {
        self.shared.net().check = check;
        (self.shared.refresh)();
    }

    /// Looks for the latest editor, on a thread.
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
            let check = match latest_editor() {
                Ok(r) => Check::Ready(r),
                Err(e) => Check::Error(e),
            };
            let notes = match &check {
                Check::Ready(Some(r)) => releases::changelog(r).ok().map(|n| (r.version, n)),
                _ => None,
            };
            {
                let mut net = shared.net();
                net.check = check;
                net.notes = notes;
            }
            (shared.refresh)();
        });
    }

    /// Downloads and installs the latest editor, on a thread.
    pub fn install(&self) {
        let release = {
            let net = self.shared.net();
            if matches!(net.install, Install::Downloading(_) | Install::Installing(_)) {
                return;
            }
            match &net.check {
                Check::Ready(Some(r)) => r.clone(),
                _ => return,
            }
        };
        // Set before the thread starts: a second click does nothing.
        self.shared.set_install(Install::Downloading(release.clone()));
        let shared = self.shared.clone();
        std::thread::spawn(move || run_install(&shared, &release));
    }

    /// Downloads and installs `release`, and returns once done. The installed versions don't change if
    /// it fails.
    pub fn install_now(&self, release: &Release) {
        run_install(&self.shared, release);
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
                    ("editor", Val::from(chosen.map_or("", |e| &e.id))),
                    ("version", Val::from(chosen.map_or("", |e| &e.version))),
                    ("removed", Val::from(removed.as_str())),
                    ("hours", Val::Int((now.saturating_sub(p.opened) / 3600) as i64)),
                ])
            })
            .collect();
        let newest = editors.first().map(|e| e.id.clone());
        let installed: Vec<Val> = editors
            .iter()
            .map(|e| {
                Val::record([
                    ("id", Val::from(e.id.as_str())),
                    ("version", Val::from(e.version.as_str())),
                    ("folder", Val::from(e.dir.to_string_lossy().as_ref())),
                    ("newest", Val::Bool(Some(&e.id) == newest.as_ref() && e.id != DEV)),
                    ("dev", Val::Bool(e.id == DEV)),
                ])
            })
            .collect();

        let net = self.shared.net();
        let (state, release, message) = match &net.check {
            Check::Idle => ("idle", None, ""),
            Check::Dev => ("dev", None, ""),
            Check::Checking => ("checking", None, ""),
            Check::Ready(r) => ("ready", r.as_ref(), ""),
            Check::Error(m) => ("error", None, m.as_str()),
        };
        let release_val = Val::record([
            ("state", Val::from(state)),
            (
                "version",
                Val::from(release.map_or_else(String::new, Release::display)),
            ),
            ("stable", Val::Bool(release.is_some_and(|r| r.stable))),
            (
                "size",
                Val::from(release.map_or_else(String::new, |r| megabytes(r.asset_size))),
            ),
            (
                "installed",
                Val::Bool(release.is_some_and(|r| editors.iter().any(|e| e.id == r.version.id()))),
            ),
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
        let (state, version, progress, message) = match &net.install {
            Install::Idle => ("idle", String::new(), 0.0, ""),
            Install::Downloading(r) => {
                let got =
                    std::fs::metadata(self.shared.downloads().join(&r.asset_name)).map_or(0, |m| m.len());
                let progress = if r.asset_size > 0 {
                    (got as f64 / r.asset_size as f64).min(1.0)
                } else {
                    0.0
                };
                ("downloading", r.display(), progress, "")
            }
            Install::Installing(r) => ("installing", r.display(), 1.0, ""),
            Install::Error(m) => ("error", String::new(), 0.0, m.as_str()),
        };
        let install = Val::record([
            ("state", Val::from(state)),
            ("version", Val::from(version)),
            ("progress", Val::Float(progress)),
            ("message", Val::from(message)),
        ]);
        Val::record([
            ("projects", Val::from(projects)),
            ("editors", Val::from(installed)),
            ("release", release_val),
            ("notes", notes),
            ("install", install),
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
        Some(Ok(match name {
            "appVersion" => Val::from(veka::version::display()),
            "hubState" => self.state(),
            "hubOpen" => said(self.open(Path::new(&text(0)), &text(1))),
            "hubNew" => said(self.create(Path::new(&text(0)), &text(1), &text(2))),
            "hubAdd" => said(self.add(Path::new(&text(0)))),
            "hubForget" => said(self.forget(Path::new(&text(0)))),
            "hubReveal" => said(reveal(Path::new(&text(0)))),
            "hubRemove" => said(self.remove(&text(0))),
            "hubCheck" => {
                self.check();
                Val::Bool(true)
            }
            "hubInstall" => {
                self.install();
                Val::Bool(true)
            }
            _ => return None,
        }))
    }
}

/// The latest Release with an editor for this system (a stable Veka only looks at stable ones).
fn latest_editor() -> Result<Option<Release>, String> {
    let suffix = releases::editor_suffix().ok_or("There is no editor for this system.")?;
    let json = releases::fetch()?;
    Ok(releases::latest(&json, suffix, veka::version::is_stable()))
}

fn run_install(shared: &Arc<Shared>, release: &Release) {
    let dir = shared.downloads();
    let file = dir.join(&release.asset_name);
    let _ = std::fs::remove_file(&file);
    shared.set_install(Install::Downloading(release.clone()));
    // The progress bar follows the size of the file.
    let ticker = shared.clone();
    std::thread::spawn(move || {
        while matches!(ticker.net().install, Install::Downloading(_)) {
            std::thread::sleep(Duration::from_millis(200));
            (ticker.refresh)();
        }
    });
    let done = std::fs::create_dir_all(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))
        .and_then(|()| releases::download(release, &file))
        .and_then(|()| {
            shared.set_install(Install::Installing(release.clone()));
            Store::new(&shared.data)
                .install(&file, release.version, None)
                .map(|_| ())
        });
    let _ = std::fs::remove_file(&file);
    shared.set_install(match done {
        Ok(()) => Install::Idle,
        Err(e) => Install::Error(e),
    });
}

/// A project error, in the interface's language (English).
fn describe(e: ProjectError) -> String {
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

/// Starts the editor `exe` on `project`, in its own process.
pub fn launch_editor(exe: &Path, project: &Path) -> Result<(), String> {
    // From an app bundle, `open` brings the editor's window to the front.
    let app = exe
        .ancestors()
        .nth(3)
        .filter(|a| cfg!(target_os = "macos") && a.extension().is_some_and(|e| e == "app"));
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
