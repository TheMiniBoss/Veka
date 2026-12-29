use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use veka_lang::Diagnostic;

use crate::library::{AddonLoader, Library, Resolved};
use crate::manifest::Manifest;
use crate::plugin::{InstalledPlugin, PluginLibrary};

pub const SOURCES_DIR: &str = "Sources";
pub const RESOURCES_DIR: &str = "Ressources";
/// The folder of the project's custom symbols (`.vkglyph`), in `Ressources/`.
pub const SYMBOLS_DIR: &str = "Symbols";
/// Les sous-dossiers de `Ressources/` créés avec un projet.
pub const RESOURCE_DIRS: [&str; 5] = ["Images", "Audio", "Video", "Icones", "Polices"];
/// Le nom du manifeste dans un paquet macOS.
const PACKAGE_MANIFEST: &str = "projet.veka";

/// Où est le manifeste.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// `MonApp/MonApp.veka` : un dossier et un fichier marqueur (Windows, Linux).
    Folder,
    /// `MonApp.veka/projet.veka` : un dossier-paquet (macOS).
    Package,
}

impl Layout {
    /// La présentation de l'OS courant.
    pub fn native() -> Self {
        if cfg!(target_os = "macos") {
            Layout::Package
        } else {
            Layout::Folder
        }
    }
}

#[derive(Debug)]
pub enum ProjectError {
    Io(std::io::Error),
    /// Pas de manifeste trouvé à ce chemin.
    NotAProject(PathBuf),
    /// Le manifeste a des erreurs.
    Manifest(Vec<Diagnostic>),
    /// Le nom ne peut pas servir de nom de dossier.
    BadName(String),
    AlreadyExists(PathBuf),
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::NotAProject(p) => write!(
                f,
                "{} n'est pas un projet Veka (pas de fichier .veka)",
                p.display()
            ),
            Self::Manifest(d) => {
                write!(f, "manifeste invalide : ")?;
                for (i, e) in d.iter().filter(|e| e.is_error()).enumerate() {
                    if i > 0 {
                        write!(f, " ; ")?;
                    }
                    write!(f, "{e}")?;
                }
                Ok(())
            }
            Self::BadName(n) => write!(f, "« {n} » ne peut pas servir de nom de projet"),
            Self::AlreadyExists(p) => write!(f, "{} existe déjà", p.display()),
        }
    }
}

impl std::error::Error for ProjectError {}

impl From<std::io::Error> for ProjectError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

/// Un défaut de structure, avec une phrase pour un débutant.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    /// Le fichier concerné, relatif à la racine.
    pub file: String,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct Project {
    root: PathBuf,
    manifest_path: PathBuf,
    pub manifest: Manifest,
}

impl Project {
    /// Crée un projet `nom` dans `parent` : `Hello`, les dossiers, le manifeste.
    pub fn create(parent: &Path, nom: &str, layout: Layout) -> Result<Self, ProjectError> {
        let nom = nom.trim();
        if nom.is_empty()
            || nom.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
            || nom.starts_with('.')
        {
            return Err(ProjectError::BadName(nom.to_string()));
        }
        let (root, manifest_path) = match layout {
            Layout::Folder => {
                let root = parent.join(nom);
                (root.clone(), root.join(format!("{nom}.veka")))
            }
            Layout::Package => {
                let root = parent.join(format!("{nom}.veka"));
                (root.clone(), root.join(PACKAGE_MANIFEST))
            }
        };
        if root.exists() {
            return Err(ProjectError::AlreadyExists(root));
        }
        let mut manifest = Manifest::new(nom);
        manifest.icone = None;
        fs::create_dir_all(root.join(SOURCES_DIR))?;
        for d in RESOURCE_DIRS {
            fs::create_dir_all(root.join(RESOURCES_DIR).join(d))?;
        }
        fs::write(root.join(&manifest.entree), template_app(nom))?;
        crate::agents::write_guide(&root, crate::agents::AppLanguage::Vk)?;
        let project = Self {
            root,
            manifest_path,
            manifest,
        };
        project.save()?;
        Ok(project)
    }

    /// Ouvre un projet : le fichier `.veka`, le dossier qui le contient, ou le paquet.
    pub fn open(path: &Path) -> Result<Self, ProjectError> {
        let manifest_path =
            find_manifest(path).ok_or_else(|| ProjectError::NotAProject(path.to_path_buf()))?;
        let root = manifest_path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let source = fs::read_to_string(&manifest_path)?;
        let manifest = Manifest::parse(&source).map_err(ProjectError::Manifest)?;
        Ok(Self {
            root,
            manifest_path,
            manifest,
        })
    }

    /// Écrit le manifeste.
    pub fn save(&self) -> Result<(), ProjectError> {
        fs::write(&self.manifest_path, self.manifest.to_source())?;
        Ok(())
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn manifest_path(&self) -> &Path {
        &self.manifest_path
    }

    /// What people open: the `.veka` file, or the `.veka` package folder (macOS).
    pub fn document_path(&self) -> &Path {
        match self.layout() {
            Layout::Folder => &self.manifest_path,
            Layout::Package => &self.root,
        }
    }

    pub fn layout(&self) -> Layout {
        if self
            .manifest_path
            .file_name()
            .is_some_and(|n| n == PACKAGE_MANIFEST)
        {
            Layout::Package
        } else {
            Layout::Folder
        }
    }

    /// Le chemin absolu d'un chemin du projet (écrit avec des `/`).
    pub fn resolve(&self, relative: &str) -> PathBuf {
        relative.split('/').fold(self.root.clone(), |p, s| p.join(s))
    }

    /// The folder of its custom symbols: `Ressources/Symbols`.
    pub fn symbols_dir(&self) -> PathBuf {
        self.root.join(RESOURCES_DIR).join(SYMBOLS_DIR)
    }

    /// Adds its custom symbols (the `.vkglyph` files of `Ressources/Symbols`), for `Image(symbol:)`.
    /// Returns the errors of the files that could not be read.
    pub fn load_symbols(&self) -> Vec<String> {
        veka_symbols::register_dir(&self.symbols_dir()).1
    }

    /// Its translation catalogs: the `.vktrad` (and `.xcstrings`) files of `Ressources/`, sorted.
    pub fn string_catalogs(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        walk(&self.root.join(RESOURCES_DIR), &self.root, &mut out);
        out.retain(|p| p.ends_with(".vktrad") || p.ends_with(".xcstrings"));
        out.sort();
        out.iter().map(|p| self.resolve(p)).collect()
    }

    /// Tous les `.vk` de `Sources/`, triés, en chemins relatifs à la racine.
    pub fn sources(&self) -> Vec<String> {
        let mut out = Vec::new();
        walk(&self.root.join(SOURCES_DIR), &self.root, &mut out);
        out.retain(|p| p.ends_with(".vk"));
        out.sort();
        out
    }

    /// The project that contains `path` (a file or a folder inside it), looking up from it.
    pub fn find_for(path: &Path) -> Option<Self> {
        path.ancestors()
            .filter(|p| p.is_dir())
            .find_map(|p| find_manifest(p).and_then(|m| Self::open(&m).ok()))
    }

    /// Where this project's add-ons are looked for: its `Addons/`, the user's library, Veka's own.
    pub fn library(&self) -> Library {
        Library::for_project(&self.root)
    }

    /// `veka.lock`, next to the manifest.
    pub fn lock_path(&self) -> PathBuf {
        self.manifest_path
            .parent()
            .unwrap_or(&self.root)
            .join(crate::library::LOCK_FILE)
    }

    /// The add-ons the project activates and those they need, one version of each. `veka.lock` is
    /// written when it changes (versions or files), so the project reopens the same elsewhere.
    pub fn resolve_addons(&self) -> Result<Resolved, Vec<String>> {
        let lock_path = self.lock_path();
        let lock = crate::library::read_lock(&lock_path);
        let resolved = self
            .library()
            .resolve(&self.manifest.addons, &self.manifest.plugins, &lock)?;
        if !self.manifest.addons.is_empty() {
            let plugins = crate::library::read_lock_section(&lock_path, "plugins");
            self.write_lock(&resolved.locked(), &plugins);
        }
        Ok(resolved)
    }

    /// Where this project's plugins are looked for: its `Plugins/`, the user's library, Veka's own.
    pub fn plugin_library(&self) -> PluginLibrary {
        PluginLibrary::for_project(&self.root)
    }

    /// The plugins the project activates and those they need, one version of each (written in
    /// `veka.lock`, like the add-ons).
    pub fn resolve_plugins(&self) -> Result<Vec<InstalledPlugin>, Vec<String>> {
        let lock_path = self.lock_path();
        let lock = crate::library::read_lock_section(&lock_path, "plugins");
        let resolved = self.plugin_library().resolve(&self.manifest.plugins, &lock)?;
        if !self.manifest.plugins.is_empty() {
            let addons = crate::library::read_lock(&lock_path);
            let plugins: Vec<_> = resolved.iter().map(InstalledPlugin::locked).collect();
            self.write_lock(&addons, &plugins);
        }
        Ok(resolved)
    }

    /// The plugins the project activates, looked for only in `library` (an exported app: its own
    /// `plugins/` folder). `veka.lock` is left as it is.
    pub fn resolve_plugins_in(&self, library: &PluginLibrary) -> Result<Vec<InstalledPlugin>, Vec<String>> {
        let lock = crate::library::read_lock_section(&self.lock_path(), "plugins");
        library.resolve(&self.manifest.plugins, &lock)
    }

    /// The `.vk` prefixes of the plugins the project activates (`sfml` for `sfml.loadTexture(…)`),
    /// read from their manifests without loading them: for the tools that check a `.vk`.
    pub fn plugin_prefixes(&self) -> Vec<String> {
        self.plugin_views().into_iter().map(|(p, _)| p).collect()
    }

    /// The prefix of each plugin it activates, with the names of its views (`views` of `plugin.vk`), for
    /// `use prefix` in its `.vk` files.
    pub fn plugin_views(&self) -> Vec<(String, Vec<String>)> {
        self.active_plugins()
            .into_iter()
            .map(|p| (p.manifest.prefix, p.manifest.views))
            .collect()
    }

    /// The plugins it activates, without loading them; those that can be found when they do not all resolve.
    /// `veka.lock` is left as it is.
    pub fn active_plugins(&self) -> Vec<InstalledPlugin> {
        let lib = self.plugin_library();
        let lock = crate::library::read_lock_section(&self.lock_path(), "plugins");
        match lib.resolve(&self.manifest.plugins, &lock) {
            Ok(r) => r,
            // What can be found: the installed plugins of these ids.
            Err(_) => lib
                .all()
                .into_iter()
                .filter(|p| self.manifest.plugins.iter().any(|d| d.id == p.manifest.id))
                .collect(),
        }
    }

    /// The folders of the add-ons and of the plugins the project uses (none when they cannot be resolved).
    /// `veka.lock` is left as it is.
    pub(crate) fn in_use(&self) -> (Vec<PathBuf>, Vec<PathBuf>) {
        let lock_path = self.lock_path();
        let m = &self.manifest;
        let addons = self
            .library()
            .resolve(&m.addons, &m.plugins, &crate::library::read_lock(&lock_path))
            .map_or_else(|_| Vec::new(), |r| r.addons.into_iter().map(|a| a.dir).collect());
        let lock = crate::library::read_lock_section(&lock_path, "plugins");
        let plugins = self
            .plugin_library()
            .resolve(&m.plugins, &lock)
            .map_or_else(|_| Vec::new(), |r| r.into_iter().map(|p| p.dir).collect());
        (addons, plugins)
    }

    fn write_lock(&self, addons: &[crate::library::Locked], plugins: &[crate::library::Locked]) {
        let path = self.lock_path();
        let text = crate::library::lock_text(addons, plugins);
        if fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
            let _ = fs::write(&path, text);
        }
    }

    /// Reads the imports of a file of the project in `dir`: relative paths, and the activated add-ons.
    pub fn loader(&self, dir: PathBuf) -> AddonLoader {
        AddonLoader::new(dir, self.resolve_addons(), self.library())
    }

    /// Like [`loader`](Self::loader), but `veka.lock` is left as it is: for the tools that only read.
    pub fn reading_loader(&self, dir: PathBuf) -> AddonLoader {
        let lock = crate::library::read_lock(&self.lock_path());
        let library = self.library();
        let resolved = library.resolve(&self.manifest.addons, &self.manifest.plugins, &lock);
        AddonLoader::new(dir, resolved, library)
    }

    /// Vérifie la structure : fichiers cités qui existent, `Sources/` présent. La syntaxe des `.vk`
    /// est vérifiée par le cœur partagé (`veka-tooling`), pas ici.
    pub fn check_structure(&self) -> Vec<Problem> {
        let mut out = Vec::new();
        let mut need = |file: &str, what: &str| {
            if !self.resolve(file).is_file() {
                out.push(Problem {
                    file: file.to_string(),
                    message: format!("{what} “{file}” was not found"),
                });
            }
        };
        need(&self.manifest.entree, "the entry file");
        if let Some(i) = &self.manifest.icone {
            need(i, "the icon");
        }
        if let Some(c) = &self.manifest.couleurs {
            need(c, "the colors file");
        }
        if !self.root.join(SOURCES_DIR).is_dir() {
            out.push(Problem {
                file: SOURCES_DIR.into(),
                message: "the Sources folder was not found".into(),
            });
        }
        if self.manifest.entree.starts_with('/') || self.manifest.entree.contains("..") {
            out.push(Problem {
                file: self.manifest.entree.clone(),
                message: "the entry file must stay inside the project".into(),
            });
        }
        out
    }
}

/// The loader for the imports of the `.vk` file `file`: with the add-ons of its project when it is in
/// one, relative imports only otherwise.
pub fn loader_for_file(file: &Path) -> AddonLoader {
    let dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
    match Project::find_for(&dir) {
        Some(p) => p.loader(dir),
        None => AddonLoader::plain(dir),
    }
}

/// Adds the custom symbols of the project of the `.vk` file `file`, if it is in one. Returns the errors
/// of the files that could not be read.
pub fn load_symbols_for_file(file: &Path) -> Vec<String> {
    file.parent()
        .and_then(Project::find_for)
        .map(|p| p.load_symbols())
        .unwrap_or_default()
}

/// The translation catalogs of the project that contains `file` (none outside a project).
pub fn string_catalogs_for_file(file: &Path) -> Vec<PathBuf> {
    file.parent()
        .and_then(Project::find_for)
        .map(|p| p.string_catalogs())
        .unwrap_or_default()
}

/// Trouve le manifeste à partir d'un fichier, d'un dossier ou d'un paquet.
fn find_manifest(path: &Path) -> Option<PathBuf> {
    if path.is_file() {
        return path
            .extension()
            .is_some_and(|e| e == "veka")
            .then(|| path.to_path_buf());
    }
    if !path.is_dir() {
        return None;
    }
    let package = path.join(PACKAGE_MANIFEST);
    if package.is_file() {
        return Some(package);
    }
    let name = path.file_name()?.to_string_lossy().to_string();
    let named = path.join(format!("{}.veka", name.trim_end_matches(".veka")));
    if named.is_file() {
        return Some(named);
    }
    // Un seul `.veka` dans le dossier : c'est lui.
    let mut found = fs::read_dir(path)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e == "veka"));
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for e in entries.filter_map(Result::ok) {
        let p = e.path();
        if p.is_dir() {
            walk(&p, root, out);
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

fn template_app(nom: &str) -> String {
    format!(
        "view App {{\n    VStack(alignment: .leading, spacing: .small) {{\n        Text(\"{}\")\n            .font(size: 72)\n            .fontWeight(.semibold)\n        Text(\"Say here what people open this app for.\")\n            .font(.title3)\n            .foregroundStyle(.Foreground.secondary)\n    }}\n    .padding(.xxl)\n    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)\n    .ambientBackground()\n}}\n",
        nom.replace(['\\', '"'], "")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::Platform;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("veka-project-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_project_loads_its_custom_symbols() {
        let parent = tmp("symbols");
        let p = Project::create(&parent, "Glyphs", Layout::Folder).unwrap();
        fs::create_dir_all(p.symbols_dir()).unwrap();
        fs::write(
            p.symbols_dir().join("logo.vkglyph"),
            "glyph \"project.test.logo\" {\n  layer { path \"M4 4 L20 20\" }\n}\n",
        )
        .unwrap();
        fs::write(p.symbols_dir().join("wrong.vkglyph"), "glyph {").unwrap();
        let entry = p.resolve(&p.manifest.entree);
        let errors = load_symbols_for_file(&entry);
        let _ = fs::remove_dir_all(&parent);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(veka_symbols::exists("project.test.logo"));
    }

    #[test]
    fn manifest_roundtrip() {
        let mut m = Manifest::new("Mon \"App\"");
        m.icone = Some("Ressources/Icone.png".into());
        m.plateformes = vec![Platform::Web, Platform::Windows];
        assert_eq!(Manifest::parse(&m.to_source()).unwrap(), m);
        m.documents = vec![crate::DocumentSpec {
            nom: "Note".into(),
            extensions: vec!["note".into(), "txt".into()],
        }];
        let source = m.to_source();
        assert!(
            source.contains(r#"documents: [{ nom: "Note", extensions: ["note", "txt"] }]"#),
            "{source}"
        );
        assert_eq!(Manifest::parse(&source).unwrap(), m);
    }

    #[test]
    fn manifest_errors_have_positions() {
        let errs = Manifest::parse(
            "{ nom: 3, id: \"x\", version: \"1\", entree: \"a.vk\", vue: \"A\", plateformes: [\"linux\"] }",
        )
        .unwrap_err();
        assert_eq!(errs.len(), 2, "{errs:?}");
        assert!(errs[0].message.contains("nom"));
        assert!(errs[1].message.contains("plateforme"));
        assert!(Manifest::parse("[1]").is_err());
        assert!(Manifest::parse("{ nom: ").is_err());
    }

    #[test]
    fn unknown_field_is_only_a_warning() {
        let src = Manifest::new("A")
            .to_source()
            .replace("}\n", "    couleur: \"x\",\n}\n");
        assert!(Manifest::parse(&src).is_ok());
    }

    #[test]
    fn create_and_open_both_layouts() {
        let dir = tmp("create");
        let a = Project::create(&dir, "MonApp", Layout::Folder).unwrap();
        assert!(dir.join("MonApp/MonApp.veka").is_file());
        assert!(dir.join("MonApp/Ressources/Images").is_dir());
        assert_eq!(a.layout(), Layout::Folder);
        assert!(
            fs::read_to_string(dir.join("MonApp/AGENTS.md"))
                .unwrap()
                .contains("VG-MODERN-01")
        );
        assert_eq!(
            fs::read_to_string(dir.join("MonApp/CLAUDE.md")).unwrap(),
            "@AGENTS.md\n"
        );
        let b = Project::create(&dir, "Autre", Layout::Package).unwrap();
        assert!(dir.join("Autre.veka/projet.veka").is_file());
        assert_eq!(b.layout(), Layout::Package);

        // Ouvrir par le marqueur, le dossier ou le paquet.
        for p in [
            dir.join("MonApp/MonApp.veka"),
            dir.join("MonApp"),
            dir.join("Autre.veka"),
        ] {
            let opened = Project::open(&p).unwrap();
            assert!(opened.check_structure().is_empty(), "{p:?}");
        }
        assert_eq!(
            Project::open(&dir.join("MonApp")).unwrap().sources(),
            ["Sources/App.vk"]
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn create_rejects_bad_names_and_existing() {
        let dir = tmp("bad");
        for n in ["", "a/b", ".caché", "x:y"] {
            assert!(
                matches!(
                    Project::create(&dir, n, Layout::Folder),
                    Err(ProjectError::BadName(_))
                ),
                "{n}"
            );
        }
        Project::create(&dir, "A", Layout::Folder).unwrap();
        assert!(matches!(
            Project::create(&dir, "A", Layout::Folder),
            Err(ProjectError::AlreadyExists(_))
        ));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn open_errors() {
        let dir = tmp("open");
        assert!(matches!(Project::open(&dir), Err(ProjectError::NotAProject(_))));
        assert!(matches!(
            Project::open(&dir.join("rien")),
            Err(ProjectError::NotAProject(_))
        ));
        fs::write(dir.join("x.veka"), "{ nom: 1 }").unwrap();
        assert!(matches!(Project::open(&dir), Err(ProjectError::Manifest(_))));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn check_structure_finds_missing_files() {
        let dir = tmp("check");
        let mut p = Project::create(&dir, "A", Layout::Folder).unwrap();
        p.manifest.icone = Some("Ressources/Icone.png".into());
        p.manifest.entree = "Sources/Autre.vk".into();
        let problems = p.check_structure();
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(problems[0].message.contains("entry file"));
        let _ = fs::remove_dir_all(dir);
    }
}
