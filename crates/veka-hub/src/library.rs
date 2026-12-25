//! The Library: the packages of the catalogue the website publishes, installed into the user's library,
//! where Veka Editor finds and activates them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use veka::lang::Val;
use veka_project::addon::valid_id;
use veka_project::library::Source;
use veka_project::packages::{self, Package, PackageKind};
use veka_project::plugin::PLUGINS_DIR;
use veka_project::registry::{Download, Entry, release_url};
use veka_project::renamed::current_id;
use veka_project::semver::{Version, VersionReq};
use veka_project::{PluginLibrary, library::ADDONS_DIR};

/// The catalogue, published by the website.
pub const INDEX_URL: &str = "https://theminiboss.github.io/Veka/library.json";
/// Where the website serves the official packages.
const FILES_URL: &str = "https://theminiboss.github.io/Veka/library/files/";

/// Downloads a URL to a file.
pub type Fetcher = Arc<dyn Fn(&str, &Path) -> Result<(), String> + Send + Sync>;

/// Where the catalogue stands.
#[derive(Clone, Debug, Default, PartialEq)]
enum Catalogue {
    #[default]
    Idle,
    Loading,
    Ready,
    Error(String),
}

#[derive(Default)]
struct State {
    catalogue: Catalogue,
    /// The packages of the last catalogue read (kept when a later read fails).
    listings: Vec<Entry>,
    /// The packages being installed.
    busy: BTreeSet<String>,
    errors: BTreeMap<String, String>,
}

struct Shared {
    /// The user's library (`Addons/`, `Plugins/`).
    dir: Option<PathBuf>,
    downloads: PathBuf,
    state: Mutex<State>,
    refresh: Arc<dyn Fn() + Send + Sync>,
}

/// The Library of one Veka.
#[derive(Clone)]
pub struct Library {
    shared: Arc<Shared>,
    fetcher: Fetcher,
}

impl std::fmt::Debug for Library {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Library")
            .field("dir", &self.shared.dir)
            .finish_non_exhaustive()
    }
}

/// The installed copies of a package.
struct Installed {
    kind: PackageKind,
    /// The newest one.
    newest: Package,
    dirs: Vec<PathBuf>,
}

impl Library {
    /// Downloads go to `downloads`, packages to `dir` (the user's library).
    pub fn new(dir: Option<PathBuf>, downloads: PathBuf, refresh: Arc<dyn Fn() + Send + Sync>) -> Self {
        Self {
            shared: Arc::new(Shared {
                dir,
                downloads,
                state: Mutex::default(),
                refresh,
            }),
            fetcher: Arc::new(veka_install::releases::get_file),
        }
    }

    /// Downloads with `fetcher` (tests).
    pub fn with_fetcher(mut self, fetcher: Fetcher) -> Self {
        self.fetcher = fetcher;
        self
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.shared.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn changed(&self) {
        (self.shared.refresh)();
    }

    /// Reads the catalogue, on a thread.
    pub fn refresh(&self) {
        if self.lock().catalogue == Catalogue::Loading {
            return;
        }
        self.lock().catalogue = Catalogue::Loading;
        self.changed();
        let library = self.clone();
        std::thread::spawn(move || library.refresh_now());
    }

    /// [`Library::refresh`] on this thread. A failure keeps the packages read before.
    pub fn refresh_now(&self) {
        let file = self.shared.downloads.join("library.json");
        let read = self
            .download(INDEX_URL, &file)
            .and_then(|()| std::fs::read_to_string(&file).map_err(|e| e.to_string()))
            .and_then(|text| parse_index(&text));
        let _ = std::fs::remove_file(&file);
        {
            let mut state = self.lock();
            match read {
                Ok(listings) => {
                    state.listings = listings;
                    state.catalogue = Catalogue::Ready;
                }
                Err(e) => state.catalogue = Catalogue::Error(e),
            }
        }
        self.changed();
    }

    fn download(&self, url: &str, file: &Path) -> Result<(), String> {
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        let _ = std::fs::remove_file(file);
        (self.fetcher)(url, file)
    }

    /// Installs (or updates) `id`, on a thread.
    pub fn install(&self, id: &str) {
        if !self.lock().busy.insert(id.to_string()) {
            return;
        }
        self.lock().errors.remove(id);
        self.changed();
        let (library, id) = (self.clone(), id.to_string());
        std::thread::spawn(move || {
            let done = library.install_now(&id);
            let mut state = library.lock();
            state.busy.remove(&id);
            if let Err(e) = done {
                state.errors.insert(id, e);
            }
            drop(state);
            library.changed();
        });
    }

    /// Downloads the newest version of `id` that works with this Veka, checks it and puts it in the
    /// user's library.
    pub fn install_now(&self, id: &str) -> Result<(), String> {
        let entry = self
            .lock()
            .listings
            .iter()
            .find(|e| e.id == id)
            .cloned()
            .ok_or_else(|| format!("{id} isn't in the Library."))?;
        if entry.bundled {
            return Err(format!("{id} comes with Veka."));
        }
        let download = best(&entry)
            .cloned()
            .ok_or_else(|| format!("{id} needs a newer Veka."))?;
        let dir = self
            .shared
            .dir
            .as_deref()
            .ok_or("This system has no user folder.")?;
        let file = self
            .shared
            .downloads
            .join(format!("{}-{}.zip", id.replace('/', "-"), download.version));
        let done = self.download(&download.url, &file).and_then(|()| {
            entry.verify(&download, &file)?;
            packages::install(&file, dir, Source::User).map(|_| ())
        });
        let _ = std::fs::remove_file(&file);
        done
    }

    /// Removes every installed version of `id`.
    pub fn remove(&self, id: &str) -> Result<(), String> {
        let installed = self.installed();
        let package = installed
            .get(id)
            .ok_or_else(|| format!("{id} isn't installed."))?;
        let done = package.dirs.iter().try_for_each(|dir| packages::uninstall(dir));
        self.lock().errors.remove(id);
        self.changed();
        done
    }

    fn installed(&self) -> BTreeMap<String, Installed> {
        let mut out: BTreeMap<String, Installed> = BTreeMap::new();
        let Some(dir) = &self.shared.dir else {
            return out;
        };
        let addons = veka_project::Library::with_places(vec![(Source::User, dir.join(ADDONS_DIR))])
            .all()
            .into_iter()
            .map(|a| (PackageKind::Addon, a.dir));
        let plugins = PluginLibrary::with_places(vec![(Source::User, dir.join(PLUGINS_DIR))])
            .all()
            .into_iter()
            .map(|p| (PackageKind::Plugin, p.dir));
        for (kind, dir) in addons.chain(plugins) {
            let Ok(package) = Package::read(&dir, Source::User) else {
                continue;
            };
            match out.get_mut(&package.id) {
                Some(i) => {
                    i.dirs.push(dir);
                    if package.version > i.newest.version {
                        i.newest = package;
                    }
                }
                None => {
                    out.insert(
                        package.id.clone(),
                        Installed {
                            kind,
                            newest: package,
                            dirs: vec![dir],
                        },
                    );
                }
            }
        }
        out
    }

    /// `libraryState()`: `{ state, message, packages }`, the packages of the catalogue and the ones
    /// installed from elsewhere, by name.
    pub fn state(&self) -> Val {
        let installed = self.installed();
        let state = self.lock();
        let mut rows: Vec<Row> = state
            .listings
            .iter()
            .map(|e| {
                let best = best(e);
                let here = installed.get(&e.id).map(|i| i.newest.version);
                Row {
                    id: e.id.clone(),
                    kind: e.kind,
                    name: e.name.clone(),
                    description: e.description.clone(),
                    author: e.author.clone(),
                    license: e.license.clone(),
                    version: best.or(e.versions.first()).map(|d| d.version),
                    installed: here,
                    update: !e.bundled && matches!((best, here), (Some(b), Some(h)) if b.version > h),
                    compatible: best.is_some(),
                    listed: true,
                    bundled: e.bundled,
                }
            })
            .collect();
        for (id, i) in &installed {
            if state.listings.iter().any(|e| &e.id == id) {
                continue;
            }
            let p = &i.newest;
            rows.push(Row {
                id: id.clone(),
                kind: i.kind,
                name: p.name.clone(),
                description: p.description.clone(),
                author: p.author.clone(),
                license: p.license.clone(),
                version: None,
                installed: Some(p.version),
                update: false,
                compatible: true,
                listed: false,
                bundled: false,
            });
        }
        rows.sort_by_key(|r| (r.name.to_lowercase(), r.id.clone()));
        let packages: Vec<Val> = rows
            .into_iter()
            .map(|r| {
                let text = |v: Option<Version>| Val::from(v.map(|v| v.to_string()).unwrap_or_default());
                Val::record([
                    ("busy", Val::Bool(state.busy.contains(&r.id))),
                    (
                        "error",
                        Val::from(state.errors.get(&r.id).map_or("", String::as_str)),
                    ),
                    ("id", Val::from(r.id.as_str())),
                    ("kind", Val::from(r.kind.name())),
                    ("name", Val::from(r.name.as_str())),
                    ("description", Val::from(r.description.as_str())),
                    ("author", Val::from(r.author.as_str())),
                    ("license", Val::from(r.license.as_str())),
                    ("version", text(r.version)),
                    ("installed", text(r.installed)),
                    ("update", Val::Bool(r.update)),
                    ("compatible", Val::Bool(r.compatible)),
                    ("listed", Val::Bool(r.listed)),
                    ("bundled", Val::Bool(r.bundled)),
                ])
            })
            .collect();
        let (status, message) = match &state.catalogue {
            Catalogue::Idle => ("idle", ""),
            Catalogue::Loading => ("loading", ""),
            Catalogue::Ready => ("ready", ""),
            Catalogue::Error(m) => ("error", m.as_str()),
        };
        Val::record([
            ("state", Val::from(status)),
            ("message", Val::from(message)),
            ("packages", Val::from(packages)),
        ])
    }
}

/// A line of the page.
struct Row {
    id: String,
    kind: PackageKind,
    name: String,
    description: String,
    author: String,
    license: String,
    version: Option<Version>,
    installed: Option<Version>,
    update: bool,
    compatible: bool,
    listed: bool,
    /// It comes with Veka.
    bundled: bool,
}

/// The newest version that works with this Veka.
fn best(entry: &Entry) -> Option<&Download> {
    let veka = Version::veka();
    entry
        .versions
        .iter()
        .find(|d| d.veka.is_none_or(|r| r.matches(veka)))
}

/// The catalogue's packages. A version Veka can't trust (an address outside GitHub Releases and the
/// website, a broken sum) is left out, and a package without any version with it.
pub fn parse_index(text: &str) -> Result<Vec<Entry>, String> {
    let json: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("unreadable catalogue: {e}"))?;
    let packages = json["packages"]
        .as_array()
        .ok_or("unreadable catalogue: no packages")?;
    Ok(packages.iter().filter_map(entry).collect())
}

fn entry(p: &serde_json::Value) -> Option<Entry> {
    let text = |key: &str| p[key].as_str().unwrap_or_default().to_string();
    let id = text("id");
    let kind = PackageKind::from_name(p["kind"].as_str()?)?;
    let bundled = p["bundled"].as_bool().unwrap_or_default();
    let read = if bundled { bundled_version } else { version };
    let mut versions: Vec<Download> = p["versions"].as_array()?.iter().filter_map(read).collect();
    versions.sort_by_key(|d| std::cmp::Reverse(d.version));
    if !valid_id(&id) || versions.is_empty() {
        return None;
    }
    // A plugin that became official ships with Veka: an older catalogue may still list it.
    if kind == PackageKind::Plugin && current_id(&id) != id {
        return None;
    }
    Some(Entry {
        name: p["name"].as_str().map_or_else(|| id.clone(), str::to_string),
        description: text("description"),
        author: text("author"),
        license: text("license"),
        id,
        kind,
        versions,
        folder: None,
        bundled,
    })
}

/// The version of a package that comes with Veka: nothing to download.
fn bundled_version(v: &serde_json::Value) -> Option<Download> {
    Some(Download {
        version: Version::parse(v["version"].as_str()?)?,
        url: String::new(),
        sha256: String::new(),
        veka: None,
    })
}

fn version(v: &serde_json::Value) -> Option<Download> {
    let url = v["url"].as_str()?;
    let sha256 = v["sha256"].as_str()?;
    let trusted = release_url(url)
        || url
            .strip_prefix(FILES_URL)
            .is_some_and(|f| !f.is_empty() && !f.contains('/') && !f.starts_with('.'));
    if !trusted || sha256.len() != 64 || !sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(Download {
        version: Version::parse(v["version"].as_str()?)?,
        url: url.to_string(),
        sha256: sha256.to_ascii_lowercase(),
        veka: match v["veka"].as_str() {
            Some(r) => Some(VersionReq::parse(r)?),
            None => None,
        },
    })
}
