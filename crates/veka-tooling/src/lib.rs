//! Outils sans fenêtre autour du `.vk`, partagés par le serveur MCP et l'éditeur Veka.
//!
//! - [`components`] : les composants et modificateurs de Veka, avec leurs paramètres (tirés du schéma,
//!   donc toujours à jour).
//! - [`check`] / [`check_file`] : les erreurs d'un fichier `.vk`, avec ligne et colonne, imports compris.

mod check;
mod components;

pub use check::{Problem, Severity, check, check_file};
pub use components::{ChildrenInfo, ComponentInfo, ComponentKind, ParamInfo, component, components};
