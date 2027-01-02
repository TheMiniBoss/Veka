//! `veka`: Veka on the command line (`veka help`). Compiled under the name `veka-run` (so as not to clash
//! with `veka.dll` / `veka.pdb` of `veka-ffi` in `target/`); the installers copy it under the name `veka`.
//!
//! `cargo run -p veka-run -- apps/hub/hub.vk` opens a `.vk` in a window, which follows the file and its
//! imports: saving the file updates it, without losing the states. An error shows in a red banner.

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
            "Veka: {} has no view (`view Name {{ … }}`)",
            options.path.display()
        );
        std::process::exit(2);
    };
    let title = options.title.clone().unwrap_or_else(|| view.clone());
    // Every file run has the same settings, those of `veka`: the size asked for wins.
    let window = Window::new(title)
        .size(Size::new(options.size.0, options.size.1))
        .restores_frame(false);
    if let Err(e) = App::new().window_vk_with(window, &options.path, &view).run() {
        eprintln!("Veka: {e}");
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
            Err(e) => eprintln!("Veka Editor: {}: {e}", program.display()),
        }
    }
    if let Err(e) = veka_editor::run(files) {
        eprintln!("Veka Editor: {e}");
        std::process::exit(1);
    }
}
