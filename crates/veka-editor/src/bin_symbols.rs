//! `VekaSymbols`: the library of Veka's symbols, as Apple's SF Symbols app.

// No console behind the window (kept in debug, to read the errors).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

/// A faster allocator: an animated `.vk` app makes thousands of small values in each frame.
#[cfg(not(target_arch = "wasm32"))]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    veka::foundation::startup::mark("main");
    if let Err(e) = veka_editor::symbols::run() {
        eprintln!("Veka Symbols : {e}");
        std::process::exit(1);
    }
}
