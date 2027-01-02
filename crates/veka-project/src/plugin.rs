//! A plugin: native code that extends Veka (a dynamic library per platform), with a `plugin.vk` manifest.
//!
//! ```text
//! sfml/
//! ├─ plugin.vk       ← manifest
//! ├─ bin/
//! │  ├─ windows-x64/veka_sfml.dll
//! │  └─ macos-universal/libveka_sfml.dylib
//! ├─ Sources/        (optional .vk: ready-made views)
//! └─ README.md
//! ```
//!
//! ```text
//! // plugin.vk
//! {
//!     id: "veka/sfml",
//!     name: "SFML",
//!     version: "1.0.0",
//!     abi: "1.0",                       // the plugin interface it was built for (veka_plugin.h)
//!     kind: "runtime",                  // "runtime", "editor" or "host"
//!     prefix: "sfml",                   // `.vk`: `sfml.loadTexture(path)` (default: the name of the id)
//!     binaries: { windows: "bin/windows-x64/veka_sfml.dll", macos: "bin/macos-universal/libveka_sfml.dylib" },
//!     provides: ["functions"],
//!     plugins: [],
//! }
//! ```
//!
//! Plugins are found like add-ons, in `Plugins/` folders: the project's, the user's library, and the
//! ones shipped with Veka (`plugins/` next to the executable, `Contents/Resources/plugins` in a macOS bundle). A
//! project activates them in its manifest (`plugins: [{ id, version }]`); they are loaded when Veka starts.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use veka_lang::ast::{Expr, ExprKind};
use veka_lang::{Diagnostic, parse_expr};

use crate::addon::{Dependency, dependencies, inside, valid_id};
use crate::category::Category;
use crate::library::{Locked, Source, compatible, package_dirs, package_sha256, user_dir};
use crate::manifest::string;
use crate::renamed::{current_author, current_id};
use crate::semver::{Version, VersionReq};

/// The manifest file of a plugin, at the root of its folder.
pub const PLUGIN_MANIFEST: &str = "plugin.vk";
/// The folder of a project's own plugins, and of the user library's.
pub const PLUGINS_DIR: &str = "Plugins";

/// Who loads a plugin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginKind {
    /// Loaded by the editor and by an exported app (most plugins).
    Runtime,
    /// Loaded by the editor only.
    Editor,
    /// An adapter a host program links itself (SFML…): Veka never loads it.
    Host,
}

impl PluginKind {
    pub fn name(self) -> &'static str {
        match self {
            PluginKind::Runtime => "runtime",
            PluginKind::Editor => "editor",
            PluginKind::Host => "host",
        }
    }

    fn from_name(s: &str) -> Option<Self> {
        [PluginKind::Runtime, PluginKind::Editor, PluginKind::Host]
            .into_iter()
            .find(|k| k.name() == s)
    }
}

/// The platforms a plugin can have a library for, in `binaries`.
pub const BINARY_PLATFORMS: [&str; 3] = ["windows", "macos", "linux"];

/// This system's key in `binaries` (`None` where Veka loads no plugin).
pub fn current_platform() -> Option<&'static str> {
    if cfg!(windows) {
        Some("windows")
    } else if cfg!(target_os = "macos") {
        Some("macos")
    } else if cfg!(target_os = "linux") {
        Some("linux")
    } else {
        None
    }
}

/// A `plugin.vk`.
#[derive(Clone, Debug, PartialEq)]
pub struct PluginManifest {
    /// `author/name`: lowercase letters, digits, `-` and `_`.
    pub id: String,
    pub name: String,
    pub version: Version,
    /// The versions of Veka it works with (`None`: any).
    pub veka: Option<VersionReq>,
    /// The plugin interface it was built for, `(major << 16) | minor` (`veka_plugin.h`).
    pub abi: u32,
    pub kind: PluginKind,
    /// The `.vk` name of its functions: `prefix.name(…)`.
    pub prefix: String,
    /// The library of each platform (`windows`, `macos`, `linux`), relative to the plugin's folder.
    pub binaries: BTreeMap<String, String>,
    /// What it registers (`functions`, `views`…), shown by the editor.
    pub provides: Vec<String>,
    /// Programs it ships (a CLI, a helper), relative to its folder: made executable when it is installed on
    /// macOS and Linux, even from a zip made on Windows.
    pub executables: Vec<String>,
    /// The names of its views (`Scene`, `Camera`…): what a `.vk` with `use prefix` may write without the
    /// prefix, known to `veka check` and the editor without loading the library.
    pub views: Vec<String>,
    /// What its views and functions take (`signatures`), for the suggestions of the editor.
    pub signatures: Vec<Signature>,
    /// Its panels in Veka Editor (`editor: { panels: [...] }`), left out of an exported app.
    pub panels: Vec<EditorPanel>,
    pub description: String,
    pub author: String,
    pub license: String,
    /// Where the Library lists it.
    pub category: Category,
    /// Other plugins it needs.
    pub plugins: Vec<Dependency>,
}

/// What a view or a function of a package takes, shown by the suggestions of the editor.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Signature {
    /// `Camera` (a view) or `greet` (a function).
    pub name: String,
    pub doc: String,
    /// The arguments written first, without a label (`Camera("main")`), as in `params`.
    pub unlabeled: Vec<(String, String)>,
    /// Each argument, with what it accepts in a few words (`("position", "[x, y, z]")`).
    pub params: Vec<(String, String)>,
}

impl Signature {
    pub fn is_view(&self) -> bool {
        valid_view_name(&self.name)
    }
}

/// `signatures: { Camera: { doc: "…", unlabeled: { name: "text" }, params: { position: "[x, y, z]" } } }`.
fn signatures(e: &Expr, errs: &mut Vec<Diagnostic>) -> Vec<Signature> {
    let shape =
        "`signatures` is `{ Camera: { doc: \"The point of view\", params: { position: \"[x, y, z]\" } } }`";
    let ExprKind::Record(fields) = &e.kind else {
        errs.push(Diagnostic::error(e.span, shape));
        return Vec::new();
    };
    let mut out = Vec::new();
    for (name, v) in fields {
        let ExprKind::Record(parts) = &v.kind else {
            errs.push(Diagnostic::error(v.span, shape));
            continue;
        };
        let mut s = Signature {
            name: name.clone(),
            ..Signature::default()
        };
        for (k, v) in parts {
            match (k.as_str(), &v.kind) {
                ("doc", _) if string(v).is_some() => s.doc = string(v).unwrap_or_default(),
                ("params" | "unlabeled", ExprKind::Record(params)) => {
                    let list = if k == "params" {
                        &mut s.params
                    } else {
                        &mut s.unlabeled
                    };
                    for (p, v) in params {
                        match string(v) {
                            Some(accepts) => list.push((p.clone(), accepts)),
                            None => errs.push(Diagnostic::error(v.span, shape)),
                        }
                    }
                }
                ("doc" | "params" | "unlabeled", _) => errs.push(Diagnostic::error(v.span, shape)),
                _ => errs.push(Diagnostic::warning(
                    v.span,
                    format!("unknown field `signatures.{name}.{k}`"),
                )),
            }
        }
        out.push(s);
    }
    out
}

/// A panel of a plugin in Veka Editor: a view the plugin registers only there (`is_editor`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorPanel {
    /// Its name inside the plugin (`"inspector"`): lowercase letters, digits, `-` and `_`.
    pub id: String,
    /// What its tab shows (`"Inspector"`).
    pub title: String,
    /// Where the editor puts it.
    pub place: PanelPlace,
    /// The view the plugin registers for it (`"Inspector"`, shown as `prefix.Inspector`).
    pub view: String,
}

/// Where a panel goes in Veka Editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelPlace {
    /// With the preview (a 3D view).
    Center,
    /// Beside the code (a hierarchy).
    Left,
    /// Beside the preview (an inspector).
    Right,
    /// Under the code (a timeline).
    Bottom,
}

impl PanelPlace {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "center" => Self::Center,
            "left" => Self::Left,
            "right" => Self::Right,
            "bottom" => Self::Bottom,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Center => "center",
            Self::Left => "left",
            Self::Right => "right",
            Self::Bottom => "bottom",
        }
    }
}

/// `editor: { panels: [{ id, title, place, view }] }`.
fn editor_panels(e: &Expr, errs: &mut Vec<Diagnostic>) -> Vec<EditorPanel> {
    let shape = "`editor` is `{ panels: [{ id: \"inspector\", title: \"Inspector\", place: \"right\", view: \"Inspector\" }] }`";
    let ExprKind::Record(fields) = &e.kind else {
        errs.push(Diagnostic::error(e.span, shape));
        return Vec::new();
    };
    let mut panels = Vec::new();
    for (k, v) in fields {
        if k != "panels" {
            errs.push(Diagnostic::warning(v.span, format!("unknown field `editor.{k}`")));
            continue;
        }
        let ExprKind::Array(items) = &v.kind else {
            errs.push(Diagnostic::error(v.span, shape));
            continue;
        };
        for item in items {
            let ExprKind::Record(f) = &item.kind else {
                errs.push(Diagnostic::error(item.span, shape));
                continue;
            };
            let field = |n: &str| f.iter().find(|(k, _)| k == n).and_then(|(_, v)| string(v));
            let id = field("id").filter(|i| {
                !i.is_empty()
                    && i.bytes()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-' || c == b'_')
            });
            let view = field("view").filter(|v| valid_view_name(v));
            let place = match field("place") {
                None => Some(PanelPlace::Right),
                Some(p) => PanelPlace::parse(&p),
            };
            match (id, view, place) {
                (Some(id), Some(view), Some(place)) => panels.push(EditorPanel {
                    title: field("title").unwrap_or_else(|| id.clone()),
                    id,
                    place,
                    view,
                }),
                (None, ..) => errs.push(Diagnostic::error(
                    item.span,
                    "a panel needs an `id`: lowercase letters, digits, `-` and `_`",
                )),
                (_, None, _) => errs.push(Diagnostic::error(
                    item.span,
                    "a panel needs a `view`: the name of the view the plugin registers for it",
                )),
                (.., None) => errs.push(Diagnostic::error(
                    item.span,
                    "`place` is \"center\", \"left\", \"right\" or \"bottom\"",
                )),
            }
        }
    }
    panels
}

/// `plugin.vk` without its `editor` part, for an exported app (`None`: it has none, or does not read).
pub fn manifest_without_editor(source: &str) -> Option<String> {
    let mut e = parse_expr(source).ok()?;
    let ExprKind::Record(fields) = &mut e.kind else {
        return None;
    };
    let n = fields.len();
    fields.retain(|(k, _)| k != "editor");
    (fields.len() != n).then(|| veka_lang::print_expr(&e) + "\n")
}

/// The name of a view: a capital letter, then letters, digits and `_`.
fn valid_view_name(v: &str) -> bool {
    let mut b = v.bytes();
    b.next().is_some_and(|c| c.is_ascii_uppercase()) && b.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

/// A `.vk` name: a lowercase letter, then letters, digits and `_`.
pub fn valid_prefix(p: &str) -> bool {
    let mut b = p.bytes();
    b.next().is_some_and(|c| c.is_ascii_lowercase()) && b.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

impl PluginManifest {
    /// Reads a `plugin.vk`; every error is returned, with its position.
    pub fn parse(source: &str) -> Result<Self, Vec<Diagnostic>> {
        let expr = parse_expr(source).map_err(|e| vec![e])?;
        let ExprKind::Record(fields) = &expr.kind else {
            return Err(vec![Diagnostic::error(
                expr.span,
                "a plugin manifest is a record: `{ id: \"author/name\", … }`",
            )]);
        };
        let mut errs = Vec::new();
        let get = |name: &str| fields.iter().find(|(k, _)| k == name).map(|(_, v)| v);
        let text = |name: &str, required: bool, errs: &mut Vec<Diagnostic>| -> Option<String> {
            match get(name) {
                None if required => {
                    errs.push(Diagnostic::error(expr.span, format!("field `{name}` is missing")));
                    None
                }
                None => Some(String::new()),
                Some(e) => string(e).or_else(|| {
                    errs.push(Diagnostic::error(e.span, format!("`{name}` must be a text")));
                    None
                }),
            }
        };
        let id = text("id", true, &mut errs);
        if let (Some(id), Some(e)) = (&id, get("id"))
            && !valid_id(id)
        {
            errs.push(Diagnostic::error(
                e.span,
                "`id` is `author/name`, in lowercase letters, digits, `-` and `_`",
            ));
        }
        let name = text("name", true, &mut errs);
        let version = text("version", true, &mut errs).and_then(|v| {
            Version::parse(&v).or_else(|| {
                errs.push(Diagnostic::error(
                    get("version").map_or(expr.span, |e| e.span),
                    "`version` is `major.minor.patch`, like \"1.2.0\"",
                ));
                None
            })
        });
        let veka = match get("veka") {
            None => None,
            Some(e) => match string(e).and_then(|s| VersionReq::parse(&s)) {
                Some(r) => Some(r),
                None => {
                    errs.push(Diagnostic::error(
                        e.span,
                        "`veka` is a version request, like \"^0.1\"",
                    ));
                    None
                }
            },
        };
        let abi = match get("abi") {
            None => {
                errs.push(Diagnostic::error(
                    expr.span,
                    "field `abi` is missing: the plugin interface it was built for, like \"1.0\"",
                ));
                None
            }
            Some(e) => parse_abi(e).or_else(|| {
                errs.push(Diagnostic::error(
                    e.span,
                    "`abi` is the plugin interface, like \"1.0\" (or 1)",
                ));
                None
            }),
        };
        let kind = match text("kind", false, &mut errs).as_deref() {
            None | Some("") => Some(PluginKind::Runtime),
            Some(k) => PluginKind::from_name(k).or_else(|| {
                errs.push(Diagnostic::error(
                    get("kind").map_or(expr.span, |e| e.span),
                    "`kind` is \"runtime\", \"editor\" or \"host\"",
                ));
                None
            }),
        };
        let prefix = match get("prefix") {
            Some(e) => string(e).filter(|p| valid_prefix(p)).or_else(|| {
                errs.push(Diagnostic::error(
                    e.span,
                    "`prefix` is a `.vk` name: a lowercase letter, then letters, digits and `_`",
                ));
                None
            }),
            None => id.as_deref().and_then(|id| {
                let p = id.split_once('/').map_or(id, |(_, n)| n).replace('-', "_");
                valid_prefix(&p).then_some(p).or_else(|| {
                    errs.push(Diagnostic::error(
                        expr.span,
                        "the name of the id is not a `.vk` name: give a `prefix`",
                    ));
                    None
                })
            }),
        };
        let binaries = match get("binaries") {
            None => BTreeMap::new(),
            Some(e) => binaries(e, &mut errs),
        };
        let provides = match get("provides") {
            None => Vec::new(),
            Some(e) => match &e.kind {
                ExprKind::Array(items) => items.iter().filter_map(string).collect(),
                _ => {
                    errs.push(Diagnostic::error(e.span, "`provides` is an array of texts"));
                    Vec::new()
                }
            },
        };
        let executables = match get("executables") {
            None => Vec::new(),
            Some(e) => match &e.kind {
                ExprKind::Array(items) => items
                    .iter()
                    .filter_map(|i| {
                        string(i).filter(|p| inside(p)).or_else(|| {
                            errs.push(Diagnostic::error(
                                i.span,
                                "an executable is a path inside the plugin's folder, with `/`",
                            ));
                            None
                        })
                    })
                    .collect(),
                _ => {
                    errs.push(Diagnostic::error(
                        e.span,
                        "`executables` is an array of paths: `[\"bin/tool\"]`",
                    ));
                    Vec::new()
                }
            },
        };
        let views = match get("views") {
            None => Vec::new(),
            Some(e) => match &e.kind {
                ExprKind::Array(items) => items
                    .iter()
                    .filter_map(|i| {
                        string(i).filter(|v| valid_view_name(v)).or_else(|| {
                            errs.push(Diagnostic::error(
                                i.span,
                                "a view is a capital letter, then letters, digits and `_`",
                            ));
                            None
                        })
                    })
                    .collect(),
                _ => {
                    errs.push(Diagnostic::error(
                        e.span,
                        "`views` is an array of names: `[\"Scene\", \"Camera\"]`",
                    ));
                    Vec::new()
                }
            },
        };
        let signatures = get("signatures").map_or_else(Vec::new, |e| signatures(e, &mut errs));
        // A view with a signature needs no second mention in `views`.
        let mut views: Vec<String> = views;
        for s in signatures.iter().filter(|s| s.is_view()) {
            if !views.contains(&s.name) {
                views.push(s.name.clone());
            }
        }
        let panels = get("editor").map_or_else(Vec::new, |e| editor_panels(e, &mut errs));
        let description = text("description", false, &mut errs);
        let author = text("author", false, &mut errs);
        let license = text("license", false, &mut errs);
        let plugins = get("plugins").map_or_else(Vec::new, |e| dependencies(e, "plugins", &mut errs));
        let category = Category::read(get("category"), &mut errs);
        for (k, v) in fields {
            const KNOWN: [&str; 19] = [
                "id",
                "name",
                "version",
                "veka",
                "abi",
                "kind",
                "prefix",
                "binaries",
                "provides",
                "executables",
                "views",
                "signatures",
                "editor",
                "description",
                "author",
                "license",
                "category",
                "plugins",
                "platforms",
            ];
            if !KNOWN.contains(&k.as_str()) {
                errs.push(Diagnostic::warning(v.span, format!("unknown field `{k}`")));
            }
        }
        if errs.iter().any(Diagnostic::is_error) {
            return Err(errs);
        }
        let id = id.unwrap();
        let author = current_author(&id, author.unwrap());
        Ok(Self {
            category: Category::of(current_id(&id), category),
            id: current_id(&id).to_string(),
            name: name.unwrap(),
            version: version.unwrap(),
            veka,
            abi: abi.unwrap(),
            kind: kind.unwrap(),
            prefix: prefix.unwrap(),
            binaries,
            provides,
            executables,
            views,
            signatures,
            panels,
            description: description.unwrap(),
            author,
            license: license.unwrap(),
            plugins,
        })
    }

    /// The library of this system, relative to the plugin's folder.
    pub fn binary(&self) -> Option<&str> {
        self.binaries.get(current_platform()?).map(String::as_str)
    }
}

/// `"1.2"` or `1`: `(major << 16) | minor`.
fn parse_abi(e: &Expr) -> Option<u32> {
    let (major, minor) = match &e.kind {
        ExprKind::Int(i) => (u32::try_from(*i).ok()?, 0),
        _ => {
            let s = string(e)?;
            let (a, b) = s.split_once('.').unwrap_or((&s, "0"));
            (a.parse().ok()?, b.parse().ok()?)
        }
    };
    (major <= 0xffff && minor <= 0xffff).then_some((major << 16) | minor)
}

fn binaries(e: &Expr, errs: &mut Vec<Diagnostic>) -> BTreeMap<String, String> {
    let ExprKind::Record(fields) = &e.kind else {
        errs.push(Diagnostic::error(
            e.span,
            "`binaries` is a record: `{ windows: \"bin/x.dll\", macos: \"bin/libx.dylib\" }`",
        ));
        return BTreeMap::new();
    };
    let mut out = BTreeMap::new();
    for (k, v) in fields {
        if !BINARY_PLATFORMS.contains(&k.as_str()) {
            errs.push(Diagnostic::error(
                v.span,
                format!("`binaries`: unknown platform `{k}` (windows, macos or linux)"),
            ));
            continue;
        }
        match string(v).filter(|p| inside(p)) {
            Some(p) => {
                out.insert(k.clone(), p);
            }
            None => errs.push(Diagnostic::error(
                v.span,
                "a library is a path inside the plugin's folder, with `/`",
            )),
        }
    }
    out
}

/// A plugin found on disk.
#[derive(Clone, Debug, PartialEq)]
pub struct InstalledPlugin {
    pub manifest: PluginManifest,
    pub dir: PathBuf,
    pub source: Source,
}

impl InstalledPlugin {
    /// The library of this system, if the plugin has one.
    pub fn binary_path(&self) -> Option<PathBuf> {
        Some(self.dir.join(self.manifest.binary()?))
    }

    /// `SFML 1.0.0`.
    pub fn title(&self) -> String {
        format!("{} {}", self.manifest.name, self.manifest.version)
    }

    pub fn locked(&self) -> Locked {
        Locked {
            id: self.manifest.id.clone(),
            version: self.manifest.version,
            sha256: package_sha256(&self.dir),
        }
    }
}

/// The places where plugins are looked for, the first one first.
#[derive(Clone, Debug, Default)]
pub struct PluginLibrary {
    places: Vec<(Source, PathBuf)>,
}

impl PluginLibrary {
    /// The project's `Plugins/`, the user library's, the plugins shipped with Veka.
    pub fn for_project(root: &Path) -> Self {
        let mut places = vec![(Source::Project, root.join(PLUGINS_DIR))];
        if let Some(d) = user_dir() {
            places.push((Source::User, d.join(PLUGINS_DIR)));
        }
        if let Some(d) = bundled_plugins_dir() {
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

    /// Every plugin of every place (a manifest that cannot be read is skipped).
    pub fn all(&self) -> Vec<InstalledPlugin> {
        package_dirs(&self.places, PLUGIN_MANIFEST)
            .into_iter()
            .filter_map(|(source, dir)| {
                let m = PluginManifest::parse(&fs::read_to_string(dir.join(PLUGIN_MANIFEST)).ok()?).ok()?;
                Some(InstalledPlugin {
                    manifest: m,
                    dir,
                    source,
                })
            })
            .collect()
    }

    /// Resolves the plugins a project activates and those they need, one version of each: the
    /// project's own copy wins, then the version of `lock`, then the newest. Errors are sentences.
    pub fn resolve(
        &self,
        wanted: &[Dependency],
        lock: &[Locked],
    ) -> Result<Vec<InstalledPlugin>, Vec<String>> {
        let all = self.all();
        let veka = Version::veka();
        let mut out: Vec<InstalledPlugin> = Vec::new();
        let mut errors = Vec::new();
        let mut todo: Vec<(Dependency, String)> = wanted
            .iter()
            .map(|d| (d.clone(), "the project".to_string()))
            .collect();
        let mut first: BTreeMap<String, (Dependency, String)> = BTreeMap::new();
        while !todo.is_empty() {
            let (dep, by) = todo.remove(0);
            let asked = first
                .entry(dep.id.clone())
                .or_insert((dep.clone(), by.clone()))
                .clone();
            if let Some(chosen) = out.iter().find(|p| p.manifest.id == dep.id) {
                if !dep.version.matches(chosen.manifest.version)
                    && !compatible(&dep.version, &asked.0.version)
                {
                    errors.push(format!(
                        "plugin `{}`: {} asks for {} and {by} for {}; only one version can be used in a project",
                        dep.id, asked.1, asked.0.version, dep.version
                    ));
                }
                continue;
            }
            let mut candidates: Vec<&InstalledPlugin> =
                all.iter().filter(|p| p.manifest.id == dep.id).collect();
            if candidates.is_empty() {
                errors.push(format!("plugin `{}` ({by} asks for it) is not installed", dep.id));
                continue;
            }
            candidates.sort_by(|a, b| {
                a.source
                    .cmp(&b.source)
                    .then(b.manifest.version.cmp(&a.manifest.version))
            });
            let fits = |p: &&&InstalledPlugin| {
                dep.version.matches(p.manifest.version) && p.manifest.veka.is_none_or(|r| r.matches(veka))
            };
            let locked = lock.iter().find(|l| l.id == dep.id);
            let pick = candidates
                .iter()
                .filter(|p| p.source == Source::Project)
                .find(fits)
                .or_else(|| {
                    locked.and_then(|l| {
                        candidates
                            .iter()
                            .filter(fits)
                            .find(|p| p.manifest.version == l.version)
                    })
                })
                .or_else(|| {
                    candidates
                        .iter()
                        .filter(fits)
                        .max_by_key(|p| (p.manifest.version, std::cmp::Reverse(p.source)))
                });
            let Some(pick) = pick else {
                let too_new = candidates
                    .iter()
                    .filter(|p| dep.version.matches(p.manifest.version))
                    .find_map(|p| p.manifest.veka.filter(|r| !r.matches(veka)));
                errors.push(match too_new {
                    Some(r) => format!(
                        "plugin `{}` needs Veka {r} (this is Veka {veka}); update the plugin or Veka",
                        dep.id
                    ),
                    None => format!(
                        "plugin `{}`: {by} asks for {} but the installed versions are {}",
                        dep.id,
                        dep.version,
                        candidates
                            .iter()
                            .map(|p| p.manifest.version.to_string())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                });
                continue;
            };
            let name = format!("plugin `{}`", dep.id);
            todo.extend(pick.manifest.plugins.iter().map(|d| (d.clone(), name.clone())));
            out.push((*pick).clone());
        }
        let mut prefixes: BTreeMap<&str, &str> = BTreeMap::new();
        for p in &out {
            if let Some(other) = prefixes.insert(&p.manifest.prefix, &p.manifest.id) {
                errors.push(format!(
                    "plugins `{other}` and `{}` both use the prefix `{}`",
                    p.manifest.id, p.manifest.prefix
                ));
            }
        }
        if errors.is_empty() { Ok(out) } else { Err(errors) }
    }
}

/// The plugins shipped with Veka, next to the running executable.
pub fn bundled_plugins_dir() -> Option<PathBuf> {
    plugins_next_to(std::env::current_exe().ok()?.parent()?)
}

/// [`bundled_plugins_dir`] for a program in the folder `dir`.
fn plugins_next_to(dir: &Path) -> Option<PathBuf> {
    if dir.ends_with("Contents/MacOS") {
        // In `Resources`: `Contents/PlugIns` may only hold code, and a package has its `plugin.vk`.
        return Some(dir.parent()?.join("Resources/plugins"));
    }
    // The `veka` command is in `bin/`, its plugins beside that folder.
    if dir.ends_with("bin") {
        return Some(dir.parent()?.join("plugins"));
    }
    Some(dir.join("plugins"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::tests::tmp;

    #[test]
    fn signatures_say_what_views_and_functions_take() {
        let manifest = |rest: &str| {
            PluginManifest::parse(&format!(
                r#"{{ id: "t/solid", name: "Solid", version: "1.0.0", abi: "1.0", {rest} }}"#
            ))
        };
        let m = manifest(
            r#"views: ["Mesh"], signatures: { Lens: { doc: "Sees", unlabeled: { name: "text" }, params: { angle: "degrees" } }, area: { doc: "Its size" } }"#,
        )
        .unwrap();
        // A view with a signature is one of the views.
        assert_eq!(m.views, ["Mesh", "Lens"]);
        assert_eq!(
            m.signatures[0].params,
            [("angle".to_string(), "degrees".to_string())]
        );
        assert_eq!(
            m.signatures[0].unlabeled,
            [("name".to_string(), "text".to_string())]
        );
        assert_eq!(
            (m.signatures[0].doc.as_str(), m.signatures[1].is_view()),
            ("Sees", false)
        );
        assert!(manifest("signatures: [1]").is_err());
        assert!(manifest("signatures: { Lens: { params: { angle: 3 } } }").is_err());
        assert!(manifest("signatures: { Lens: { unlabeled: [\"name\"] } }").is_err());
        // Those of the repository read.
        for source in [
            include_str!("../../../plugins/dock/plugin.vk"),
            include_str!("../../../plugins/glass/plugin.vk"),
            include_str!("../../../examples/plugin-rust/plugin.vk"),
        ] {
            assert!(!PluginManifest::parse(source).unwrap().signatures.is_empty());
        }
    }

    #[test]
    fn the_veka_command_finds_the_plugins_above_its_bin_folder() {
        for (program, plugins) in [
            // The editor's archive and the command's: `bin/veka` and `plugins/`.
            ("/veka/CLI/1/bin", "/veka/CLI/1/plugins"),
            (
                "/a/VekaEditor.app/Contents/Resources/bin",
                "/a/VekaEditor.app/Contents/Resources/plugins",
            ),
            (
                "/a/VekaEditor.app/Contents/MacOS",
                "/a/VekaEditor.app/Contents/Resources/plugins",
            ),
            ("/veka/Editors/1", "/veka/Editors/1/plugins"),
        ] {
            assert_eq!(plugins_next_to(Path::new(program)), Some(PathBuf::from(plugins)));
        }
    }

    pub(crate) fn plugin(dir: &Path, id: &str, version: &str, extra: &str) {
        fs::create_dir_all(dir).unwrap();
        fs::write(
            dir.join(PLUGIN_MANIFEST),
            format!("{{ id: \"{id}\", name: \"{id}\", version: \"{version}\", abi: \"1.0\", {extra} }}"),
        )
        .unwrap();
    }

    /// A project, its `veka.lock` and packages from before Lyoka was official, with the Lyoka Veka ships.
    #[test]
    fn a_renamed_plugin_keeps_its_projects_and_copies() {
        let d = tmp("renamed");
        let former = "theminiboss/lyoka";
        let (user, bundled) = (d.join("user"), d.join("bundled"));
        let lib = PluginLibrary::with_places(vec![
            (Source::User, user.clone()),
            (Source::Bundled, bundled.clone()),
        ]);
        plugin(&bundled.join("veka/lyoka"), "veka/lyoka", "0.2.2", "");
        let manifest = format!(
            r#"{{ nom: "Showroom", id: "com.example.showroom", version: "1.0.0", entree: "App.vk", vue: "App",
                plugins: [{{ id: "{former}", version: "^0.2.0" }}] }}"#
        );
        let project = crate::Manifest::parse(&manifest).unwrap();
        assert_eq!(project.plugins, [dep("veka/lyoka", "^0.2.0")]);

        // The Lyoka of the user's library is gone: the one Veka ships.
        let lock = d.join("veka.lock");
        fs::write(
            &lock,
            format!(r#"{{ addons: [], plugins: [{{ id: "{former}", version: "0.2.0", sha256: "a" }}] }}"#),
        )
        .unwrap();
        let locked = crate::library::read_lock_section(&lock, "plugins");
        assert_eq!(locked[0].id, "veka/lyoka");
        let found = lib.resolve(&project.plugins, &locked).unwrap();
        assert_eq!(found[0].source, Source::Bundled);

        // A copy with the former id is the same plugin; the project keeps the version it locked.
        plugin(
            &user.join("theminiboss/lyoka/0.2.0"),
            former,
            "0.2.0",
            "author: \"TheMiniBoss\"",
        );
        let found = lib.resolve(&project.plugins, &locked).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].manifest.version, Version::new(0, 2, 0));
        assert_eq!(found[0].manifest.id, "veka/lyoka");
        assert_eq!(found[0].manifest.author, "Veka");
        let found = lib.resolve(&project.plugins, &[]).unwrap();
        assert_eq!(found[0].manifest.version, Version::new(0, 2, 2), "the newest");

        // What Veka writes has the current id; add-ons are not concerned.
        assert!(!project.to_source().contains(former));
        assert_eq!(crate::library::read_lock_section(&lock, "addons"), []);
    }

    fn dep(id: &str, v: &str) -> Dependency {
        Dependency {
            id: id.into(),
            version: VersionReq::parse(v).unwrap(),
        }
    }

    #[test]
    fn panels_of_the_manifest() {
        let src = r#"{ id: "tmb/lyoka", name: "Lyoka", version: "0.1.1", abi: "1.5",
            editor: { panels: [
                { id: "inspector", title: "Inspector", place: "right", view: "Inspector" },
                { id: "timeline", view: "Timeline", place: "bottom" },
            ] } }"#;
        let m = PluginManifest::parse(src).unwrap();
        assert_eq!(m.panels.len(), 2);
        assert_eq!(m.panels[0].view, "Inspector");
        assert_eq!(m.panels[1].title, "timeline");
        assert_eq!(m.panels[1].place, PanelPlace::Bottom);
        // An exported app leaves the panels out.
        let out = manifest_without_editor(src).unwrap();
        assert!(!out.contains("editor") && out.contains("tmb/lyoka"), "{out}");
        assert!(PluginManifest::parse(&out).unwrap().panels.is_empty());
        assert_eq!(manifest_without_editor(&out), None);
        let bad = r#"{ id: "a/b", name: "B", version: "1.0.0", abi: "1.5", editor: { panels: [{ id: "x", view: "x" }] } }"#;
        assert!(PluginManifest::parse(bad).is_err());
    }

    #[test]
    fn views_of_the_manifest() {
        let m = PluginManifest::parse(
            r#"{ id: "tmb/lyoka", name: "Lyoka", version: "0.1.1", abi: "1.3", views: ["Scene", "DirectionalLight"] }"#,
        )
        .unwrap();
        assert_eq!(m.views, ["Scene", "DirectionalLight"]);
        assert!(
            PluginManifest::parse(
                r#"{ id: "a/b", name: "B", version: "1.0.0", abi: "1.3", views: ["scene"] }"#
            )
            .is_err()
        );
    }

    #[test]
    fn manifest() {
        let m = PluginManifest::parse(
            r#"{ id: "veka/sfml-extra", name: "SFML", version: "1.0.0", abi: 1, kind: "host",
                binaries: { windows: "bin/x.dll", linux: "bin/libx.so" }, provides: ["functions"] }"#,
        )
        .unwrap();
        assert_eq!(m.abi, 1 << 16);
        assert_eq!(m.kind, PluginKind::Host);
        assert_eq!(m.prefix, "sfml_extra");
        assert_eq!(m.binaries["windows"], "bin/x.dll");
        let m =
            PluginManifest::parse(r#"{ id: "a/b", name: "B", version: "1.0.0", abi: "1.3", prefix: "bee" }"#)
                .unwrap();
        assert_eq!(
            (m.abi, m.prefix.as_str(), m.kind),
            ((1 << 16) | 3, "bee", PluginKind::Runtime)
        );
        for bad in [
            r#"{ id: "a/b", name: "B", version: "1.0.0" }"#,
            r#"{ id: "a/b", name: "B", version: "1.0.0", abi: "x" }"#,
            r#"{ id: "a/b", name: "B", version: "1.0.0", abi: 1, kind: "other" }"#,
            r#"{ id: "a/b", name: "B", version: "1.0.0", abi: 1, prefix: "Big" }"#,
            r#"{ id: "a/9b", name: "B", version: "1.0.0", abi: 1 }"#,
            r#"{ id: "a/b", name: "B", version: "1.0.0", abi: 1, binaries: { amiga: "x" } }"#,
            r#"{ id: "a/b", name: "B", version: "1.0.0", abi: 1, binaries: { windows: "../x.dll" } }"#,
        ] {
            assert!(PluginManifest::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn resolve() {
        let d = tmp("plugins-resolve");
        let project = d.join("Project");
        let user = d.join("User");
        plugin(&user.join("veka/sfml/1.0.0"), "veka/sfml", "1.0.0", "");
        plugin(
            &user.join("veka/sfml/1.2.0"),
            "veka/sfml",
            "1.2.0",
            "plugins: [{ id: \"veka/gl\", version: \"^2.0\" }]",
        );
        plugin(&user.join("veka/gl"), "veka/gl", "2.1.0", "");
        plugin(&project.join("veka/dock"), "veka/dock", "0.3.0", "prefix: \"gl\"");
        let lib = PluginLibrary::with_places(vec![(Source::Project, project), (Source::User, user)]);
        let r = lib.resolve(&[dep("veka/sfml", "^1.0")], &[]).unwrap();
        let ids: Vec<String> = r
            .iter()
            .map(|p| format!("{} {}", p.manifest.id, p.manifest.version))
            .collect();
        assert_eq!(ids, ["veka/sfml 1.2.0", "veka/gl 2.1.0"]);
        // The lock keeps the older version.
        let lock = [Locked {
            id: "veka/sfml".into(),
            version: Version::new(1, 0, 0),
            sha256: String::new(),
        }];
        let r = lib.resolve(&[dep("veka/sfml", "^1.0")], &lock).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].manifest.version, Version::new(1, 0, 0));
        let e = lib
            .resolve(&[dep("veka/sfml", "^2.0"), dep("veka/nope", "1")], &[])
            .unwrap_err();
        assert!(e[0].contains("installed versions are 1.2.0, 1.0.0"), "{e:?}");
        assert!(e[1].contains("not installed"), "{e:?}");
        let e = lib
            .resolve(&[dep("veka/gl", "^2.0"), dep("veka/dock", "^0.3")], &[])
            .unwrap_err();
        assert!(e[0].contains("both use the prefix `gl`"), "{e:?}");
    }
}
