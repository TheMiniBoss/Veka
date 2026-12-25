//! The plugins shipped with Veka whose code lives in its own repository: `plugins/<name>/release.json` names
//! the published release that goes in the packages, downloaded and checked.

use std::path::{Path, PathBuf};

use veka_project::library::{Source, file_sha256};
use veka_project::packages::{self, Package, PackageKind};
use veka_project::registry::release_url;
use veka_project::{Category, Version};

use crate::bundle::copy;
use crate::{registry, root};

pub struct Published {
    pub id: &'static str,
    /// Its name, description, license and category in the Library, the same as in its manifest.
    pub name: &'static str,
    pub description: &'static str,
    pub license: &'static str,
    pub category: Category,
    /// Its `release.json`, from the root of the repository.
    release: &'static str,
    /// Its library and its commands, in `bin/`.
    windows: &'static [&'static str],
    macos: &'static [&'static str],
}

pub const PLUGINS: [Published; 1] = [Published {
    id: "veka/lyoka",
    name: "Lyoka",
    description: "3D scene views, native GPU playback and a standalone Lyoka MCP server.",
    license: "",
    category: Category::Graphics3d,
    release: "plugins/lyoka/release.json",
    windows: &["veka_plugin_lyoka.dll", "lyoka.exe"],
    macos: &["libveka_plugin_lyoka.dylib", "lyoka"],
}];

/// `{ "version": …, "url": …, "sha256": … }`.
#[derive(Debug)]
pub struct Release {
    pub version: Version,
    url: String,
    sha256: String,
}

impl Release {
    fn parse(text: &str) -> Result<Self, String> {
        let json: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let field = |name: &str| {
            json[name]
                .as_str()
                .map(str::to_string)
                .ok_or(format!("`{name}` is missing"))
        };
        let url = field("url")?;
        if !release_url(&url) {
            return Err(format!("{url} is not a file of a GitHub Release"));
        }
        Ok(Self {
            version: Version::parse(&field("version")?).ok_or("`version` is like \"1.2.0\"")?,
            url,
            sha256: field("sha256")?,
        })
    }
}

impl Published {
    /// The files of `bin/` for the system this runs on.
    fn programs(&self) -> &'static [&'static str] {
        if cfg!(windows) { self.windows } else { self.macos }
    }

    /// The code of the plugin unpacked in `dest`.
    pub fn code(&self, dest: &Path) -> Vec<PathBuf> {
        let bin = dest.join(self.id).join("bin");
        self.programs().iter().map(|f| bin.join(f)).collect()
    }

    /// The release that goes in the packages.
    pub fn release(&self) -> Result<Release, String> {
        let text = std::fs::read_to_string(root().join(self.release))
            .map_err(|e| format!("{}: {e}", self.release))?;
        Release::parse(&text).map_err(|e| format!("{}: {e}", self.release))
    }

    /// Its archive, checked: downloaded in `target/plugins`, or kept from the last time.
    pub fn archive(&self) -> Result<(PathBuf, Release), String> {
        let release = self.release()?;
        let dir = root().join("target/plugins");
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let file = dir.join(format!(
            "{}-{}.vkplugin",
            self.id.replace('/', "-"),
            release.version
        ));
        if file_sha256(&file).ok().as_ref() != Some(&release.sha256) {
            registry::download(&release.url, &file)?;
        }
        let sha256 = file_sha256(&file)?;
        if sha256 != release.sha256 {
            return Err(format!(
                "{}: the sha256 of the download is {sha256}, not {}",
                self.release, release.sha256
            ));
        }
        let (package, _) = packages::inspect(&file)?;
        self.check(&package, &release)?;
        Ok((file, release))
    }

    fn check(&self, package: &Package, release: &Release) -> Result<(), String> {
        if (package.kind, package.id.as_str(), package.version)
            != (PackageKind::Plugin, self.id, release.version)
        {
            return Err(format!(
                "{}: the archive holds {} `{}` {}, not plugin `{}` {}",
                self.release,
                package.kind.name(),
                package.id,
                package.version,
                self.id,
                release.version
            ));
        }
        let listed = (self.name, self.description, self.license, self.category);
        let manifest = (
            package.name.as_str(),
            package.description.as_str(),
            package.license.as_str(),
            package.category,
        );
        if listed != manifest {
            return Err(format!(
                "{}: the Library lists {listed:?}, the manifest says {manifest:?}",
                self.id
            ));
        }
        Ok(())
    }

    /// Puts the package in `dest/<id>`.
    pub fn unpack(&self, dest: &Path) -> Result<(), String> {
        self.unpack_archive(&self.archive()?.0, dest)
    }

    /// The files of `archive` in `dest/<id>`, with only the programs of this system.
    fn unpack_archive(&self, archive: &Path, dest: &Path) -> Result<(), String> {
        let staging = dest.join(".unpacking");
        let done = packages::install(archive, &staging, Source::Bundled).and_then(|p| {
            let to = dest.join(self.id);
            copy_package(&p.dir, &p.dir, &to, self.programs())?;
            match self.code(dest).iter().find(|f| !f.is_file()) {
                Some(missing) => Err(format!("{} is not in {}", missing.display(), archive.display())),
                None => Ok(()),
            }
        });
        let _ = std::fs::remove_dir_all(&staging);
        done
    }
}

/// Copies `dir`, a folder of the package `package`, to the same place in `to`; of its `bin/`, only `programs`.
fn copy_package(package: &Path, dir: &Path, to: &Path, programs: &[&str]) -> Result<(), String> {
    let err = |e: std::io::Error| format!("{}: {e}", dir.display());
    for entry in std::fs::read_dir(dir).map_err(err)? {
        let path = entry.map_err(err)?.path();
        if path.is_dir() {
            copy_package(package, &path, to, programs)?;
            continue;
        }
        let relative = path.strip_prefix(package).map_err(|e| e.to_string())?;
        if relative.starts_with("bin") && !programs.iter().any(|p| relative == Path::new("bin").join(p)) {
            continue;
        }
        let target = to.join(relative);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        copy(&path, &target)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn the_releases_shipped_are_well_formed() {
        for plugin in PLUGINS {
            let release =
                Release::parse(&std::fs::read_to_string(root().join(plugin.release)).unwrap()).unwrap();
            assert!(release.url.contains(&format!("/v{}/", release.version)));
            assert_eq!(release.sha256.len(), 64);
        }
        let elsewhere = r#"{ "version": "1.0.0", "url": "https://example.org/a.vkplugin", "sha256": "" }"#;
        assert!(Release::parse(elsewhere).unwrap_err().contains("GitHub Release"));
    }

    /// An archive published before the plugin was official goes under its current id, without the programs
    /// of the other system.
    #[test]
    fn a_published_plugin_is_unpacked_for_this_system() {
        let dir = std::env::temp_dir().join(format!("veka-published-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let archive = dir.join("lyoka.vkplugin");
        let plugin = &PLUGINS[0];
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
        let manifest = r#"{ id: "theminiboss/lyoka", name: "Lyoka", version: "0.2.1", abi: "1.5",
            executables: ["bin/lyoka"] }"#;
        let programs = plugin
            .windows
            .iter()
            .chain(plugin.macos)
            .map(|f| format!("bin/{f}"));
        for file in ["plugin.vk".to_string(), "examples/Showroom/App.vk".into()]
            .into_iter()
            .chain(programs)
        {
            zip.start_file(&file, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(manifest.as_bytes()).unwrap();
        }
        zip.finish().unwrap();

        let dest = dir.join("plugins");
        plugin.unpack_archive(&archive, &dest).unwrap();
        let package = dest.join("veka/lyoka");
        assert_eq!(Package::read(&package, Source::Bundled).unwrap().id, "veka/lyoka");
        assert!(package.join("examples/Showroom/App.vk").is_file());
        assert_eq!(std::fs::read_dir(package.join("bin")).unwrap().count(), 2);
        assert!(plugin.code(&dest).iter().all(|f| f.is_file()));
        assert_eq!(std::fs::read_dir(&dest).unwrap().count(), 1, "nothing left over");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(package.join("bin/lyoka"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o755);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
