//! Outils sans fenêtre autour du `.vk`, partagés par le serveur MCP et l'éditeur Veka.
//!
//! - [`components`] : les composants et modificateurs de Veka, avec leurs paramètres (tirés du schéma,
//!   donc toujours à jour).
//! - [`render_png`] : l'aperçu d'une vue en PNG, sans fenêtre (demande un GPU, même logiciel).
//! - [`check_project`] : un projet `.veka` (structure, ressources citées, chaque `.vk` de `Sources/`).
//! - [`check`] / [`check_file`] : les erreurs d'un fichier `.vk`, avec ligne et colonne, imports compris.

mod check;
mod complete;
mod components;
mod edit;
pub mod guidelines;
mod project;
mod render;

pub use check::{Problem, Severity, check, check_file};
pub use complete::{Completion, CompletionKind, CompletionList, Hover, complete, hover};
pub use components::{ChildrenInfo, ComponentInfo, ComponentKind, ParamInfo, component, components};
pub use edit::{EditReport, confine, create_project_file, edit_file, write_file};
pub use project::{FileProblem, ProjectReport, check_project, project_files};
pub use render::{ParamValue, RenderError, RenderOptions, render_png, render_rgba};
