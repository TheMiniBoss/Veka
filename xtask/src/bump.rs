//! `cargo xtask bump minor|patch|major`: raises the workspace version (`Cargo.toml`, `Cargo.lock`).
//!
//! The rules (when to raise which number) are in `Docs/VERSIONING.md`.

use std::process::ExitCode;

use crate::{cargo, root};

pub fn bump(args: &[String]) -> ExitCode {
    let Some(part) = args.first().map(String::as_str) else {
        eprintln!("usage : cargo xtask bump minor | patch | major");
        return ExitCode::FAILURE;
    };
    match run(part) {
        Ok((old, new)) => {
            println!("✓ {old} → {new}");
            println!("  Add the version to the CHANGELOG entry's title: `## {new}: …`");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("✗ {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(part: &str) -> Result<(String, String), String> {
    let path = root().join("Cargo.toml");
    let toml = std::fs::read_to_string(&path).map_err(|e| format!("Cargo.toml: {e}"))?;
    let old = crate::bundle::version();
    let new = next(&old, part)?;
    let (text, done) = replace_version(&toml, &new);
    if !done {
        return Err("no `version` in `[workspace.package]` of Cargo.toml".into());
    }
    std::fs::write(&path, text).map_err(|e| format!("Cargo.toml: {e}"))?;
    // Only the workspace's own packages change in Cargo.lock.
    let status = cargo()
        .args(["update", "--workspace", "--offline"])
        .current_dir(root())
        .status()
        .map_err(|e| format!("cargo update: {e}"))?;
    if !status.success() {
        return Err("cargo update --workspace failed".into());
    }
    Ok((old, new))
}

/// `0.1.0` + `minor` = `0.2.0`; `patch` = `0.1.1`; `major` = `1.0.0`.
pub fn next(version: &str, part: &str) -> Result<String, String> {
    let n: Vec<u32> = version
        .split('.')
        .map(|p| {
            p.parse()
                .map_err(|_| format!("version `{version}` is not major.minor.fix"))
        })
        .collect::<Result<_, _>>()?;
    let [major, minor, fix] = n[..] else {
        return Err(format!("version `{version}` is not major.minor.fix"));
    };
    Ok(match part {
        "major" => format!("{}.0.0", major + 1),
        "minor" => format!("{major}.{}.0", minor + 1),
        "patch" => format!("{major}.{minor}.{}", fix + 1),
        _ => return Err(format!("`{part}`: expected minor, patch or major")),
    })
}

/// Replaces `version = "…"` in `[workspace.package]`, keeping everything else.
fn replace_version(toml: &str, new: &str) -> (String, bool) {
    let mut section = false;
    let mut done = false;
    let mut out = String::with_capacity(toml.len());
    for line in toml.split_inclusive('\n') {
        let t = line.trim();
        if t.starts_with('[') {
            section = t == "[workspace.package]";
        } else if section && !done && t.starts_with("version") && t.contains('=') {
            let end = if line.ends_with('\n') { "\n" } else { "" };
            out.push_str(&format!("version = \"{new}\"{end}"));
            done = true;
            continue;
        }
        out.push_str(line);
    }
    (out, done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_versions() {
        assert_eq!(next("0.1.0", "minor").unwrap(), "0.2.0");
        assert_eq!(next("0.2.3", "minor").unwrap(), "0.3.0");
        assert_eq!(next("0.2.3", "patch").unwrap(), "0.2.4");
        assert_eq!(next("0.9.4", "major").unwrap(), "1.0.0");
        assert!(next("0.1", "patch").is_err());
        assert!(next("0.1.0", "huge").is_err());
    }

    #[test]
    fn only_the_workspace_version_changes() {
        let toml = "[package]\nversion = \"9.9.9\"\n\n[workspace.package]\nedition = \"2021\"\nversion = \"0.1.0\"\n\n[workspace.dependencies]\nx = { version = \"1\" }\n";
        let (out, done) = replace_version(toml, "0.2.0");
        assert!(done);
        assert_eq!(out, toml.replace("version = \"0.1.0\"", "version = \"0.2.0\""));
    }
}
