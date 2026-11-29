//! `cargo run -p veka-run -- apps/hub/hub.vk` : ouvre un fichier `.vk` dans une fenêtre.
//!
//! La fenêtre suit le fichier et ses imports : enregistrer le fichier la met à jour, sans perdre les
//! états. Une erreur s'affiche en bandeau rouge.

use veka::prelude::*;

fn main() {
    let options = match veka_run::parse_args(std::env::args().skip(1)) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let source = std::fs::read_to_string(&options.path).unwrap_or_default();
    let Some(view) = veka_run::main_view(&source, options.view.as_deref()) else {
        eprintln!(
            "Veka : {} n'a aucune vue (`view Nom {{ … }}`)",
            options.path.display()
        );
        std::process::exit(2);
    };
    let title = options.title.clone().unwrap_or_else(|| view.clone());
    let window = Window::new(title).size(Size::new(options.size.0, options.size.1));
    if let Err(e) = App::new().window_vk_with(window, &options.path, &view).run() {
        eprintln!("Veka : {e}");
        std::process::exit(1);
    }
}
