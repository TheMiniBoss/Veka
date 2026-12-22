//! What Veka (the hub) and Veka Editor share:
//!
//! - [`releases`]: the repository's GitHub Releases, downloading and checking their files;
//! - [`editors`]: the versions of the editor installed side by side;
//! - [`projects`]: the recent projects.
//!
//! Both programs keep their data in [`data_dir`].

use std::path::PathBuf;

pub mod editors;
pub mod projects;
pub mod releases;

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
