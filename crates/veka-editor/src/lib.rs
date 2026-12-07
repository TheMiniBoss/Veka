//! Veka Editor : l'éditeur `apps/editeur/editeur.vk`, embarqué dans un exécutable autonome.
//!
//! - Windows : `VekaEditor.exe`, sans console, avec son icône ; un `.veka` double-cliqué arrive en argument.
//! - macOS : `VekaEditor.app` (`cargo xtask bundle`) ; le Finder envoie le `.veka` par événement.
//!
//! Dans les deux cas, le `.vk` lit les fichiers à ouvrir avec `launchFiles()`.
//!
//! En développement, `cargo run -p veka-run -- apps/editeur/editeur.vk --size 1280x780` garde le
//! rechargement à chaud.

pub mod update;

use std::ffi::OsString;
use std::path::PathBuf;

/// Le source de l'éditeur, compilé dans l'exécutable.
pub const EDITOR_VK: &str = include_str!("../../../apps/editeur/editeur.vk");

/// La vue racine de l'éditeur.
pub const EDITOR_VIEW: &str = "App";

/// Le titre de la fenêtre.
pub const TITLE: &str = "Veka Editor";

/// La taille de la fenêtre au lancement.
pub const SIZE: (f32, f32) = (1280.0, 780.0);

/// Les fichiers à ouvrir parmi les arguments : on ignore les options (`-psn_…` que macOS ajoutait,
/// `--…`), le reste est un chemin.
pub fn launch_args(args: impl IntoIterator<Item = OsString>) -> Vec<PathBuf> {
    args.into_iter()
        .filter(|a| !a.to_string_lossy().starts_with('-'))
        .map(PathBuf::from)
        .collect()
}

/// Ouvre l'éditeur (pour `VekaEditor` et `veka editor`), avec la mise à jour automatique : cherchée
/// dès le lancement, les vues sont ré-évaluées quand son état change.
pub fn run(files: Vec<PathBuf>) -> Result<(), veka::app::AppError> {
    use veka::prelude::*;
    let app = App::new().hot_reload(false).launch_files(files);
    let refresher = app.refresher();
    let updater = update::Updater::new(move || refresher.refresh());
    let mut app = app.host_system(std::rc::Rc::new(updater.clone()));
    updater.check();
    let window = Window::new(TITLE).size(Size::new(SIZE.0, SIZE.1));
    app.window_vk_source(window, EDITOR_VK, EDITOR_VIEW);
    app.run()
}
