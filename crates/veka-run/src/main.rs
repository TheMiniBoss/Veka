//! `veka` : Veka en ligne de commande (`veka help`). Compilé sous le nom `veka-run` (pour ne pas heurter
//! `veka.dll` / `veka.pdb` de `veka-ffi` dans `target/`) ; les installateurs le copient sous le nom `veka`.
//!
//! `cargo run -p veka-run -- apps/hub/hub.vk` ouvre un `.vk` dans une fenêtre, qui suit le fichier et ses
//! imports : enregistrer le fichier la met à jour, sans perdre les états. Une erreur s'affiche en bandeau rouge.

use std::path::Path;

use veka::prelude::*;
use veka_run::{Command, HELP, Options, parse_command};

/// A faster allocator: an animated `.vk` app makes thousands of small values in each frame.
#[cfg(not(target_arch = "wasm32"))]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    veka::foundation::startup::mark("main");
    veka_editor::install_plugin_views();
    let command = match parse_command(std::env::args().skip(1)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    match command {
        Command::Check { path, design, deny } => match veka_run::check(&path, design, deny) {
            Ok(true) => {}
            Ok(false) => std::process::exit(1),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(2);
            }
        },
        Command::Run(options) => run(&options),
        Command::Strings(options) => match veka_run::strings(&options) {
            Ok(report) => println!("{report}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        },
        Command::Guide(folder) => match veka_run::guide(&folder) {
            Ok(done) => println!("{done}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        },
        Command::Editor(files) => editor(&files),
        Command::Mcp(args) => match veka_mcp::parse_args(args) {
            Ok(Some(config)) => veka_mcp::serve(&config),
            Ok(None) => eprintln!("{}", veka_mcp::USAGE),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(2);
            }
        },
        Command::Help => println!("{HELP}"),
        Command::Version => println!("veka {}", veka::version::display()),
    }
}

fn run(options: &Options) {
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

/// Veka Editor, dans ce processus (le même que `VekaEditor.exe` / `VekaEditor.app`). The command installed on
/// its own opens the editor Veka installed, when there is one.
fn editor(files: &[impl AsRef<Path>]) {
    let files: Vec<_> = files.iter().map(|f| f.as_ref().to_path_buf()).collect();
    if let Some(program) = veka_editor::hub::editor_for_this_command() {
        match std::process::Command::new(&program).args(&files).spawn() {
            Ok(_) => return,
            Err(e) => eprintln!("Veka Editor : {} : {e}", program.display()),
        }
    }
    if let Err(e) = veka_editor::run(files) {
        eprintln!("Veka Editor : {e}");
        std::process::exit(1);
    }
}
