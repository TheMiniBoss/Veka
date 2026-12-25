//! `cargo xtask registry`: checks every package of `registry/` (the Library), downloading the ones other
//! people publish; and the archives of the official packages, which the website serves.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use sha2::{Digest, Sha256};
use veka_project::library::Source;
use veka_project::packages::PackageKind;
use veka_project::registry::{Download, Entry, REGISTRY_DIR};
use veka_project::{Category, Version};

/// The largest archive the check downloads.
const MAX_BYTES: u64 = 200 * 1024 * 1024;

/// The packages of the registry, the official ones with the archive the website serves.
pub struct Package {
    pub entry: Entry,
    /// An official package: the name and bytes of its archive.
    pub archive: Option<(String, Vec<u8>)>,
}

/// Reads `registry/` and zips the official folders; their versions get their `url` (under `base`) and
/// sha256.
pub fn load(root: &Path, base: &str) -> Result<Vec<Package>, String> {
    let dir = root.join(REGISTRY_DIR);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let entries = veka_project::registry::load(&dir)?;
    entries
        .into_iter()
        .map(|mut entry| {
            let Some(folder) = entry.folder.clone() else {
                return Ok(Package { entry, archive: None });
            };
            if entry.kind == PackageKind::Plugin {
                return Err(format!(
                    "{}: official plugins ship with Veka; the Library's official packages are add-ons",
                    entry.id
                ));
            }
            let bytes = zip_package(&folder)?;
            let version = &mut entry.versions[0];
            let name = entry.id.split('/').next_back().unwrap_or_default();
            let file = format!("{name}-{}.vkaddon", version.version);
            version.url = format!("{base}library/files/{file}");
            version.sha256 = sha256(&bytes);
            Ok(Package {
                entry,
                archive: Some((file, bytes)),
            })
        })
        .collect()
}

/// The plugins that ship with Veka: the Library shows them, with nothing to download.
pub fn bundled(root: &Path) -> Result<Vec<Package>, String> {
    let entry =
        |id: &str, name: &str, description: &str, license: &str, category: Category, version: Version| {
            Package {
                entry: Entry {
                    category,
                    id: id.to_string(),
                    kind: PackageKind::Plugin,
                    name: name.to_string(),
                    description: description.to_string(),
                    author: "Veka".to_string(),
                    license: license.to_string(),
                    versions: vec![Download {
                        version,
                        url: String::new(),
                        sha256: String::new(),
                        veka: None,
                    }],
                    folder: None,
                    bundled: true,
                },
                archive: None,
            }
        };
    let mut out = Vec::new();
    for (id, src, _, _) in crate::package::BUNDLED_PLUGINS {
        let p = veka_project::packages::Package::read(&root.join(src), Source::Bundled)?;
        out.push(entry(
            id,
            &p.name,
            &p.description,
            &p.license,
            p.category,
            p.version,
        ));
    }
    for p in &crate::published::PLUGINS {
        out.push(entry(
            p.id,
            p.name,
            p.description,
            p.license,
            p.category,
            p.release()?.version,
        ));
    }
    Ok(out)
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// A folder as a zip, the same bytes for the same files.
fn zip_package(dir: &Path) -> Result<Vec<u8>, String> {
    let err = |e: &dyn std::fmt::Display| format!("{}: {e}", dir.display());
    let mut files = Vec::new();
    collect(dir, &mut files).map_err(|e| err(&e))?;
    files.sort();
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default())
        .unix_permissions(0o644);
    for path in files {
        let name = path
            .strip_prefix(dir)
            .map_err(|e| err(&e))?
            .to_string_lossy()
            .replace('\\', "/");
        zip.start_file(name, options).map_err(|e| err(&e))?;
        zip.write_all(&fs::read(&path).map_err(|e| err(&e))?)
            .map_err(|e| err(&e))?;
    }
    Ok(zip.finish().map_err(|e| err(&e))?.into_inner())
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect(&path, out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}

/// Downloads a release asset (HTTPS only, redirects included).
pub fn download(url: &str, to: &Path) -> Result<(), String> {
    let status = Command::new("curl")
        .args(["--fail", "--silent", "--show-error", "--location"])
        .args(["--proto", "=https", "--max-filesize"])
        .arg(MAX_BYTES.to_string())
        .arg("--output")
        .arg(to)
        .arg(url)
        .status()
        .map_err(|e| format!("curl: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{url} could not be downloaded"))
    }
}

/// The downloaded (or zipped) archive of `version` is the package the entry says.
fn check_version(package: &Package, version: &Download, work: &Path) -> Result<(), String> {
    let file = work.join("package.zip");
    match &package.archive {
        Some((_, bytes)) => fs::write(&file, bytes).map_err(|e| e.to_string())?,
        None => download(&version.url, &file)?,
    }
    package.entry.verify(version, &file)
}

pub fn registry() -> ExitCode {
    let root = super::root();
    let packages = match load(&root, super::site::BASE_URL) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("registry:\n{e}");
            return ExitCode::FAILURE;
        }
    };
    let work = root.join("target/registry");
    if let Err(e) = fs::create_dir_all(&work) {
        eprintln!("{}: {e}", work.display());
        return ExitCode::FAILURE;
    }
    let mut failed = 0;
    for package in &packages {
        for version in &package.entry.versions {
            match check_version(package, version, &work) {
                Ok(()) => println!("✓ {} {}", package.entry.id, version.version),
                Err(e) => {
                    eprintln!("✗ {} {}: {e}", package.entry.id, version.version);
                    failed += 1;
                }
            }
        }
    }
    for plugin in crate::published::PLUGINS {
        match plugin.archive() {
            Ok((_, release)) => println!("✓ {} {} (ships with Veka)", plugin.id, release.version),
            Err(e) => {
                eprintln!("✗ {} (ships with Veka): {e}", plugin.id);
                failed += 1;
            }
        }
    }
    if failed > 0 {
        eprintln!("registry: {failed} version(s) failed");
        return ExitCode::FAILURE;
    }
    println!("registry: {} package(s)", packages.len());
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_registry_of_the_repository_is_valid() {
        let base = "https://example.org/";
        let packages = load(&super::super::root(), base).unwrap();
        let again = load(&super::super::root(), base).unwrap();
        let work = std::env::temp_dir().join(format!("veka-registry-{}", std::process::id()));
        fs::create_dir_all(&work).unwrap();
        assert!(
            packages.iter().any(|p| p.entry.id == "veka/fireworks"),
            "the official add-on"
        );
        for (p, q) in packages.iter().zip(&again) {
            if p.archive.is_some() {
                // The same bytes, so the same sha256, at every build.
                assert_eq!(p.entry.versions[0].sha256, q.entry.versions[0].sha256);
                check_version(p, &p.entry.versions[0], &work).unwrap();
            }
        }
        let _ = fs::remove_dir_all(&work);
    }
}
