//! `VekaEditor` : l'éditeur Veka, d'un double-clic.

// Pas de console noire derrière la fenêtre (en debug, on la garde pour lire les erreurs).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use veka::prelude::*;
use veka_editor::{EDITOR_VIEW, EDITOR_VK, SIZE, TITLE, launch_args};

fn main() {
    let mut app = App::new()
        .hot_reload(false)
        .launch_files(launch_args(std::env::args_os().skip(1)));
    let window = Window::new(TITLE).size(Size::new(SIZE.0, SIZE.1));
    app.window_vk_source(window, EDITOR_VK, EDITOR_VIEW);
    if let Err(e) = app.run() {
        eprintln!("Veka Editor : {e}");
        std::process::exit(1);
    }
}
