//! `VekaPlayer`: an app exported by Veka Editor (see `veka_editor::player`).

// No console behind the window (kept in debug to read errors).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

/// A faster allocator: an animated `.vk` app makes thousands of small values in each frame.
#[cfg(not(target_arch = "wasm32"))]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    veka::foundation::startup::mark("main");
    veka_editor::install_plugin_views();
    let exe = std::env::current_exe().unwrap_or_default();
    if let Err(e) = veka_editor::player::run(&exe) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
