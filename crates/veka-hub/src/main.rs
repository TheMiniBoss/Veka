//! `Veka`: the hub, on a double-click.

// No console behind the window (kept in debug builds, to read errors).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

/// A faster allocator: an animated `.vk` app makes thousands of small values in each frame.
#[cfg(not(target_arch = "wasm32"))]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    // Options (`-psn_…`, `--…`) aside, the arguments are projects to open.
    let files = std::env::args_os()
        .skip(1)
        .filter(|a| !a.to_string_lossy().starts_with('-'))
        .map(std::path::PathBuf::from)
        .collect();
    if let Err(e) = veka_hub::run(files) {
        eprintln!("Veka: {e}");
        std::process::exit(1);
    }
}
