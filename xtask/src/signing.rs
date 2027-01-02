//! The signature of what a Release holds (`Docs/SIGNING.md`). Without the variables below, nothing changes:
//! no signature on Windows, an ad hoc one on macOS (required on Apple Silicon).
//!
//! - `VEKA_SIGNTOOL_ARGS` (Windows): what `signtool sign` needs to know the certificate, separated by spaces,
//!   for example `/sha1 <thumbprint> /tr http://time.certum.pl /td sha256`. `VEKA_SIGNTOOL`: the path of
//!   `signtool.exe`, otherwise the newest one of the Windows SDK.
//! - `VEKA_MAC_IDENTITY` (macOS): the name of a Developer ID Application certificate of the keychain.
//! - `VEKA_NOTARY_KEY`, `VEKA_NOTARY_KEY_ID`, `VEKA_NOTARY_ISSUER` (macOS): the App Store Connect key (a
//!   `.p8` file) that sends the apps to Apple's notary service.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::bundle::run;

/// The value of a variable, `None` when it is empty: an unset secret of GitHub Actions is an empty string.
fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

// ---------------------------------------------------------------------------------------------
// Windows

/// Never signed: an exported app is a copy of it, which takes the project's icon (that would break the
/// signature) and has its own author.
const UNSIGNED: &str = "VekaPlayer.exe";

/// `signtool sign` with its certificate.
pub struct SignTool {
    exe: PathBuf,
    args: Vec<String>,
}

impl SignTool {
    /// `None` without `VEKA_SIGNTOOL_ARGS`.
    pub fn from_env() -> Result<Option<Self>, String> {
        let Some(args) = var("VEKA_SIGNTOOL_ARGS") else {
            return Ok(None);
        };
        let exe = var("VEKA_SIGNTOOL")
            .map(PathBuf::from)
            .or_else(newest_signtool)
            .ok_or("signtool.exe not found: install the Windows SDK, or set VEKA_SIGNTOOL")?;
        Ok(Some(Self {
            exe,
            args: sign_args(&args),
        }))
    }

    pub fn sign(&self, file: &Path) -> Result<(), String> {
        run(Command::new(&self.exe).args(&self.args).arg(file))
    }

    /// Signs every program and library in `dir`, but the player of exported apps.
    pub fn sign_dir(&self, dir: &Path) -> Result<(), String> {
        let mut files = Vec::new();
        programs(dir, &mut files)?;
        files.iter().try_for_each(|f| self.sign(f))
    }

    /// The argument of `ISCC.exe` that declares the sign tool `veka` of `Veka.iss` (`$q`: a quote, `$f`: the
    /// file). Inno Setup signs the uninstaller with it, which only it can do.
    pub fn inno(&self) -> String {
        format!("/Sveka=$q{}$q {} $f", self.exe.display(), self.args.join(" "))
    }
}

fn sign_args(args: &str) -> Vec<String> {
    ["sign", "/fd", "sha256"]
        .into_iter()
        .chain(args.split_whitespace())
        .map(String::from)
        .collect()
}

fn programs(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.is_dir() {
            programs(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "exe" || e == "dll")
            && path.file_name().is_some_and(|n| n != UNSIGNED)
        {
            out.push(path);
        }
    }
    Ok(())
}

/// `signtool.exe` of the newest Windows SDK (`Windows Kits\10\bin\10.0.…\x64`).
fn newest_signtool() -> Option<PathBuf> {
    let kits = PathBuf::from(std::env::var_os("ProgramFiles(x86)")?).join("Windows Kits/10/bin");
    std::fs::read_dir(kits)
        .ok()?
        .flatten()
        .map(|e| e.path().join("x64/signtool.exe"))
        .filter(|p| p.is_file())
        .max()
}

// ---------------------------------------------------------------------------------------------
// macOS

/// Signs a library, a program or an app: with the Developer ID of `VEKA_MAC_IDENTITY`, otherwise ad hoc.
pub fn codesign(code: &Path) -> Result<(), String> {
    let mut cmd = Command::new("codesign");
    cmd.args(["--force", "--sign"]);
    match var("VEKA_MAC_IDENTITY") {
        // What the notary service asks for: the hardened runtime and a timestamp.
        Some(identity) => cmd
            .arg(identity)
            .args(["--options", "runtime", "--timestamp", "--entitlements"])
            .arg(crate::root().join("installer/macos/entitlements.plist")),
        None => cmd.arg("-"),
    };
    run(cmd.arg(code))
}

/// Signs a disk image, which holds no code of its own: only with a Developer ID.
pub fn codesign_image(dmg: &Path) -> Result<(), String> {
    match var("VEKA_MAC_IDENTITY") {
        Some(identity) => run(Command::new("codesign")
            .args(["--force", "--timestamp", "--sign", &identity])
            .arg(dmg)),
        None => Ok(()),
    }
}

/// Sends an archive or a disk image to Apple's notary service and waits for its answer. `false` without the
/// key: nothing was sent.
pub fn notarize(file: &Path) -> Result<bool, String> {
    let (Some(key), Some(id), Some(issuer)) = (
        var("VEKA_NOTARY_KEY"),
        var("VEKA_NOTARY_KEY_ID"),
        var("VEKA_NOTARY_ISSUER"),
    ) else {
        return Ok(false);
    };
    let out = Command::new("xcrun")
        .args(["notarytool", "submit", "--wait", "--output-format", "json"])
        .args(["--key", &key, "--key-id", &id, "--issuer", &issuer])
        .arg(file)
        .output()
        .map_err(|e| format!("notarytool: {e}"))?;
    let answer = String::from_utf8_lossy(&out.stdout);
    // A refused file is an answer like another one: the exit code alone does not tell.
    if out.status.success() && accepted(&answer) {
        return Ok(true);
    }
    Err(format!(
        "{}: not notarized\n{answer}{}\n`xcrun notarytool log <id>` says why",
        file.display(),
        String::from_utf8_lossy(&out.stderr)
    ))
}

fn accepted(answer: &str) -> bool {
    let compact: String = answer.chars().filter(|c| !c.is_whitespace()).collect();
    compact.contains(r#""status":"Accepted""#)
}

/// Attaches Apple's answer to an app or a disk image, so that it also opens without a network.
pub fn staple(file: &Path) -> Result<(), String> {
    run(Command::new("xcrun").args(["stapler", "staple"]).arg(file))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inno_gets_the_same_command() {
        let tool = SignTool {
            exe: PathBuf::from("C:/Kits/signtool.exe"),
            args: sign_args("/sha1 AB12  /td sha256"),
        };
        assert_eq!(
            tool.inno(),
            "/Sveka=$qC:/Kits/signtool.exe$q sign /fd sha256 /sha1 AB12 /td sha256 $f"
        );
    }

    #[test]
    fn the_player_of_exported_apps_stays_unsigned() {
        let dir = std::env::temp_dir().join(format!("veka-xtask-sign-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        for f in ["VekaEditor.exe", "VekaPlayer.exe", "bin/plugin.dll", "plugin.vk"] {
            std::fs::write(dir.join(f), f).unwrap();
        }
        let mut found = Vec::new();
        programs(&dir, &mut found).unwrap();
        found.sort();
        assert_eq!(found, [dir.join("VekaEditor.exe"), dir.join("bin/plugin.dll")]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn only_an_accepted_answer_is_one() {
        assert!(accepted(
            r#"{"id":"1","status": "Accepted","message":"Processing complete"}"#
        ));
        assert!(!accepted(r#"{"id":"1","status":"Invalid"}"#));
        assert!(!accepted(""));
    }
}
