//! What Veka (the hub) and Veka Editor share:
//!
//! - [`releases`]: the repository's GitHub Releases, downloading and checking their files;
//! - [`installs`]: the editor, the veka command and the SDK, their versions side by side;
//! - [`projects`]: the recent projects;
//! - [`update`]: replacing the running program with a downloaded installer.
//!
//! Both programs keep their data in [`data_dir`].

use std::path::PathBuf;

pub mod installs;
pub mod projects;
pub mod releases;
pub mod update;

/// Where Veka's program is, as it last ran, for the editor to send people back to it.
const HUB: &str = "hub-path";

/// Veka notes where it runs from.
pub fn record_hub(data: &std::path::Path, program: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(data)?;
    std::fs::write(data.join(HUB), program.to_string_lossy().as_bytes())
}

/// Veka's program, if it is still where it last ran from.
pub fn recorded_hub(data: &std::path::Path) -> Option<PathBuf> {
    let program = PathBuf::from(std::fs::read_to_string(data.join(HUB)).ok()?);
    program.is_file().then_some(program)
}

/// The folder of Veka's data for this user: `$VEKA_DATA` when set (tests), else
/// `%LOCALAPPDATA%\Veka`, `~/Library/Application Support/Veka` or `$XDG_DATA_HOME/veka`.
pub fn data_dir() -> Option<PathBuf> {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(d) = env("VEKA_DATA") {
        return Some(d);
    }
    if cfg!(windows) {
        env("LOCALAPPDATA").map(|d| d.join("Veka"))
    } else if cfg!(target_vendor = "apple") {
        env("HOME").map(|h| h.join("Library/Application Support/Veka"))
    } else {
        env("XDG_DATA_HOME")
            .or_else(|| env("HOME").map(|h| h.join(".local/share")))
            .map(|d| d.join("veka"))
    }
}
