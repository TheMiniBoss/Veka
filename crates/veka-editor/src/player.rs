//! `VekaPlayer`: the program of an exported app. The export copies it under the app's name, next to the
//! project (`app/`, or `Contents/Resources/app` in a macOS app) and its plugins (`plugins/`, or
//! `Contents/PlugIns`), and it opens the project's window. See `veka_project::export`.

use std::path::Path;

use veka_project::Project;
use veka_project::export::{app_plugin_dir, app_project_dir};

/// Opens the app exported around the executable `exe`.
pub fn run(exe: &Path) -> Result<(), String> {
    use veka::prelude::*;
    let dir = app_project_dir(exe).ok_or("no folder for the app")?;
    let project = Project::open(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    // Only the plugins it was exported with.
    if let Some(plugins) = app_plugin_dir(exe) {
        veka::app::plugins::only_from(plugins);
    }
    let m = &project.manifest;
    let window = Window::new(m.fenetre.titre.as_str())
        .size(Size::new(m.fenetre.largeur as f32, m.fenetre.hauteur as f32));
    App::new()
        .hot_reload(false)
        .launch_files(crate::launch_args(std::env::args_os().skip(1)))
        .window_vk_with(window, project.resolve(&m.entree), &m.vue)
        .run()
        .map_err(|e| e.to_string())
}
