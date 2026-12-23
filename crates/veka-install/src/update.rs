//! Replacing the running program with a downloaded installer, for Veka and Veka Editor:
//!
//! - Windows: the setup runs silently, installs Veka in place and reopens it (`/relaunch=yes`);
//! - macOS: `Veka.app` is copied from the disk image; a script puts it in place once this program has
//!   quit, then opens it.
//!
//! The caller quits right after [`apply`].

use std::path::{Path, PathBuf};
#[cfg(any(windows, target_os = "macos"))]
use std::process::Command;

/// The `.app` that runs `program` (`…/X.app/Contents/MacOS/x`).
pub fn app_bundle(program: &Path) -> Option<&Path> {
    program
        .ancestors()
        .nth(3)
        .filter(|a| a.extension().is_some_and(|e| e == "app"))
}

/// Whether `program` is installed for everyone (in one of the `program_files` folders): updating it then
/// asks for administrator rights.
pub fn installed_for_all_users(program: &Path, program_files: &[PathBuf]) -> bool {
    program_files.iter().any(|f| program.starts_with(f))
}

/// The Windows setup's arguments for an update.
pub fn setup_arguments(all_users: bool) -> [&'static str; 5] {
    let scope = if all_users { "/ALLUSERS" } else { "/CURRENTUSER" };
    [
        "/SILENT",
        "/SUPPRESSMSGBOXES",
        "/NORESTART",
        "/relaunch=yes",
        scope,
    ]
}

/// Where Veka goes on macOS, from the running program: over itself for Veka, next to Veka Editor.
pub fn mac_destination(program: &Path) -> Option<PathBuf> {
    let app = app_bundle(program)?;
    if program.file_name().is_some_and(|n| n == "VekaEditor") {
        Some(app.parent()?.join("Veka.app"))
    } else {
        Some(app.to_path_buf())
    }
}

/// Windows: runs the setup `installer`, which replaces the program and reopens Veka.
#[cfg(windows)]
pub fn apply(installer: &Path, _work: &Path) -> Result<(), String> {
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let program_files: Vec<PathBuf> = ["ProgramFiles", "ProgramW6432"]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .collect();
    Command::new(installer)
        .args(setup_arguments(installed_for_all_users(&program, &program_files)))
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("installer: {e}"))
}

/// macOS: copies `Veka.app` from the disk image `installer` next to its destination (the image is mounted
/// in `work`); once this program has quit, a script puts it in place and opens it.
#[cfg(target_os = "macos")]
pub fn apply(installer: &Path, work: &Path) -> Result<(), String> {
    use std::process::Stdio;

    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let app = mac_destination(&program).ok_or("not running from an app")?;
    let mount = work.join("mnt");
    std::fs::create_dir_all(&mount).map_err(|e| e.to_string())?;
    run(Command::new("/usr/bin/hdiutil")
        .args(["attach", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint"])
        .arg(&mount)
        .arg(installer))?;
    let parent = app.parent().ok_or("app folder not found")?;
    let new = parent.join(".Veka-update.app");
    let _ = std::fs::remove_dir_all(&new);
    let copied = run(Command::new("/usr/bin/ditto")
        .arg(mount.join("Veka.app"))
        .arg(&new));
    let _ = run(Command::new("/usr/bin/hdiutil")
        .args(["detach", "-quiet"])
        .arg(&mount));
    copied.map_err(|e| format!("cannot copy into {}: {e}", parent.display()))?;
    let old = parent.join(".Veka-old.app");
    let script = r#"while kill -0 "$1" 2>/dev/null; do sleep 0.2; done
rm -rf "$4"
[ ! -e "$2" ] || mv "$2" "$4"
mv "$3" "$2" && rm -rf "$4"
open "$2""#;
    Command::new("/bin/sh")
        .args(["-c", script, "veka-update"])
        .arg(std::process::id().to_string())
        .arg(&app)
        .arg(&new)
        .arg(&old)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("update script: {e}"))
}

#[cfg(target_os = "macos")]
fn run(cmd: &mut Command) -> Result<(), String> {
    let out = cmd.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn apply(_installer: &Path, _work: &Path) -> Result<(), String> {
    Err("updates are not supported on this platform".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    #[test]
    fn the_app_bundle_that_runs_a_program() {
        assert_eq!(
            app_bundle(Path::new("/Applications/Veka.app/Contents/MacOS/Veka")),
            Some(Path::new("/Applications/Veka.app"))
        );
        assert_eq!(app_bundle(Path::new("/opt/veka/bin/x/Veka")), None);
    }

    #[test]
    fn the_installer_keeps_the_scope_and_reopens_veka() {
        let pf = [PathBuf::from("C:/Program Files")];
        assert!(installed_for_all_users(
            Path::new("C:/Program Files/Veka/Veka.exe"),
            &pf
        ));
        assert!(!installed_for_all_users(
            Path::new("C:/Users/a/AppData/Local/Programs/Veka/Veka.exe"),
            &pf
        ));
        assert_eq!(
            setup_arguments(true),
            [
                "/SILENT",
                "/SUPPRESSMSGBOXES",
                "/NORESTART",
                "/relaunch=yes",
                "/ALLUSERS"
            ]
        );
        assert_eq!(setup_arguments(false)[4], "/CURRENTUSER");
    }

    #[test]
    fn on_macos_veka_replaces_itself_and_goes_next_to_an_editor() {
        let to = |p: &str| mac_destination(Path::new(p));
        let veka = Some(PathBuf::from("/Applications/Veka.app"));
        assert_eq!(to("/Applications/Veka.app/Contents/MacOS/Veka"), veka);
        assert_eq!(to("/Applications/VekaEditor.app/Contents/MacOS/VekaEditor"), veka);
        assert_eq!(to("/tmp/target/debug/Veka"), None);
    }
}
