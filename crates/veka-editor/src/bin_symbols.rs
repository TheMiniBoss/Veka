//! `VekaSymbols`: the library of Veka's symbols, as Apple's SF Symbols app.

// No console behind the window (kept in debug, to read the errors).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() {
    veka::foundation::startup::mark("main");
    if let Err(e) = veka_editor::symbols::run() {
        eprintln!("Veka Symbols : {e}");
        std::process::exit(1);
    }
}
