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

mod manifest;
mod project;

pub use manifest::{Manifest, Platform, WindowSpec};
pub use project::{Layout, Problem, Project, ProjectError, RESOURCE_DIRS, RESOURCES_DIR, SOURCES_DIR};
