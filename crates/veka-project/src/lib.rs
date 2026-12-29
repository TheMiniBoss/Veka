//! Le projet `.veka` : un dossier avec `Sources/`, `Ressources/` et un manifeste en `.vk`.
//!
//! ```text
//! Windows / Linux                 macOS
//! MonApp/                         MonApp.veka/   (paquet)
//! ├─ MonApp.veka  ← double-clic   ├─ projet.veka
//! ├─ Sources/                     ├─ Sources/
//! └─ Ressources/                  └─ Ressources/
//! ```
//!
//! Ce crate ne dessine rien : l'éditeur, le MCP et l'export s'en servent pour créer, ouvrir et vérifier un
//! projet de la même façon.

pub mod addon;
pub mod agents;
mod category;
pub mod design;
mod exe_icon;
pub mod export;
pub mod library;
mod manifest;
pub mod packages;
pub mod plugin;
mod project;
pub mod registry;
pub mod renamed;
pub mod semver;

pub use addon::{AddonManifest, Dependency, Permission};
pub use category::Category;
pub use library::{AddonLoader, Library, Resolved};
pub use manifest::{DocumentSpec, Manifest, Platform, WindowSpec};
pub use plugin::{
    EditorPanel, InstalledPlugin, PanelPlace, PluginKind, PluginLibrary, PluginManifest, Signature,
};
pub use project::{
    Layout, Problem, Project, ProjectError, RESOURCE_DIRS, RESOURCES_DIR, SOURCES_DIR, SYMBOLS_DIR,
    load_symbols_for_file, loader_for_file, string_catalogs_for_file,
};
pub use semver::{Version, VersionReq};
