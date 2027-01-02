//! `VekaEditor`: the Veka editor, with a double-click.

// No black console behind the window (in debug it stays, to read the errors).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

/// A faster allocator: an animated `.vk` app makes thousands of small values in each frame.
#[cfg(not(target_arch = "wasm32"))]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    veka::foundation::startup::mark("main");
    veka_editor::install_plugin_views();
    let files = veka_editor::launch_args(std::env::args_os().skip(1));
    if let Err(e) = veka_editor::run(files) {
        eprintln!("Veka Editor: {e}");
        std::process::exit(1);
    }
}
