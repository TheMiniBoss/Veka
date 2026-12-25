//! The Library's registry: the packages anyone can install, listed in `registry/` of the Veka repository
//! and published by the website as `library.json`.
//!
//! - `registry/<author>/<name>.vk`: a package someone else publishes. Its archives stay in their own GitHub
//!   Releases, each pinned by its sha256.
//! - `registry/veka/<name>/`: an official package, its folder. The website zips and serves it.

use std::fs;
use std::path::{Path, PathBuf};

use veka_lang::ast::{Expr, ExprKind};
use veka_lang::{Diagnostic, parse_expr};

use crate::addon::{ADDON_MANIFEST, AddonManifest, valid_id};
use crate::category::Category;
use crate::library::{Source, file_sha256};
use crate::manifest::string;
use crate::packages::{self, Package, PackageKind};
use crate::plugin::{PLUGIN_MANIFEST, PluginManifest};
use crate::semver::{Version, VersionReq};

/// The registry's folder, at the root of the repository.
pub const REGISTRY_DIR: &str = "registry";
/// The author of the official packages, which only they may use.
pub const OFFICIAL_AUTHOR: &str = "veka";

/// A package of the registry.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub kind: PackageKind,
    pub name: String,
    pub description: String,
    pub author: String,
    pub license: String,
    pub category: Category,
    /// Newest first.
    pub versions: Vec<Download>,
    /// An official package: its folder. The `url` and `sha256` of its versions are empty until the
    /// website zips it.
    pub folder: Option<PathBuf>,
    /// It ships with Veka: there is nothing to install, and its versions have no `url` or `sha256`.
    pub bundled: bool,
}

/// One version of a package and where to download it.
#[derive(Clone, Debug, PartialEq)]
pub struct Download {
    pub version: Version,
    pub url: String,
    /// The sha256 of the archive (64 hexadecimal digits, lowercase).
    pub sha256: String,
    /// The versions of Veka it works with.
    pub veka: Option<VersionReq>,
}

impl Entry {
    /// Reads `registry/<author>/<name>.vk`; `id` is `author/name`, from the path.
    pub fn parse(id: &str, source: &str) -> Result<Self, Vec<Diagnostic>> {
        let expr = parse_expr(source).map_err(|e| vec![e])?;
        let ExprKind::Record(fields) = &expr.kind else {
            return Err(vec![Diagnostic::error(
                expr.span,
                "a registry entry is a record: `{ kind: \"addon\", name: \"…\", versions: […] }`",
            )]);
        };
        let mut errs = Vec::new();
        if !valid_id(id) {
            errs.push(Diagnostic::error(
                expr.span,
                "the path gives the id `author/name`, in lowercase letters, digits, `-` and `_`",
            ));
        } else if id.split('/').next() == Some(OFFICIAL_AUTHOR) {
            errs.push(Diagnostic::error(
                expr.span,
                "`veka/` is kept for the official packages: they are folders of registry/veka",
            ));
        }
        let get = |name: &str| fields.iter().find(|(k, _)| k == name).map(|(_, v)| v);
        let text = |name: &str, required: bool, errs: &mut Vec<Diagnostic>| -> String {
            match get(name) {
                None => {
                    if required {
                        errs.push(Diagnostic::error(expr.span, format!("field `{name}` is missing")));
                    }
                    String::new()
                }
                Some(e) => string(e).unwrap_or_else(|| {
                    errs.push(Diagnostic::error(e.span, format!("`{name}` must be a text")));
                    String::new()
                }),
            }
        };
        let kind = text("kind", true, &mut errs);
        let kind = PackageKind::from_name(&kind).unwrap_or_else(|| {
            if let Some(e) = get("kind") {
                errs.push(Diagnostic::error(e.span, "`kind` is \"addon\" or \"plugin\""));
            }
            PackageKind::Addon
        });
        let name = text("name", true, &mut errs);
        let description = text("description", false, &mut errs);
        let author = text("author", false, &mut errs);
        let license = text("license", false, &mut errs);
        let mut versions = match get("versions") {
            Some(Expr {
                kind: ExprKind::Array(items),
                ..
            }) if !items.is_empty() => items.iter().filter_map(|e| download(e, &mut errs)).collect(),
            e => {
                errs.push(Diagnostic::error(
                    e.map_or(expr.span, |e| e.span),
                    "`versions` lists at least one `{ version, url, sha256 }`",
                ));
                Vec::new()
            }
        };
        versions.sort_by_key(|d: &Download| std::cmp::Reverse(d.version));
        if let Some(w) = versions.windows(2).find(|w| w[0].version == w[1].version) {
            errs.push(Diagnostic::error(
                expr.span,
                format!("version {} is listed twice", w[0].version),
            ));
        }
        let category = match get("category") {
            None => None,
            // The Library only lists the categories it has.
            e => Category::read(e, &mut Vec::new()).or_else(|| {
                errs.push(Diagnostic::error(
                    e.map_or(expr.span, |e| e.span),
                    "`category` is one of the Library's: see Docs/VEKA_LIBRARY.md",
                ));
                None
            }),
        };
        for (k, v) in fields {
            const KNOWN: [&str; 7] = [
                "kind",
                "name",
                "description",
                "author",
                "license",
                "category",
                "versions",
            ];
            if !KNOWN.contains(&k.as_str()) {
                errs.push(Diagnostic::warning(v.span, format!("unknown field `{k}`")));
            }
        }
        if errs.iter().any(Diagnostic::is_error) {
            return Err(errs);
        }
        Ok(Self {
            id: id.to_string(),
            kind,
            name,
            description,
            author,
            license,
            category: Category::of(id, category),
            versions,
            folder: None,
            bundled: false,
        })
    }

    /// An official package, from its folder.
    fn official(id: &str, dir: &Path) -> Result<Self, String> {
        let package = Package::read(dir, Source::Bundled)?;
        if package.id != id {
            return Err(format!("the manifest's id is `{}`, not `{id}`", package.id));
        }
        let read = |file: &str| fs::read_to_string(dir.join(file)).unwrap_or_default();
        let veka = match package.kind {
            PackageKind::Addon => AddonManifest::parse(&read(ADDON_MANIFEST))
                .ok()
                .and_then(|m| m.veka),
            PackageKind::Plugin => PluginManifest::parse(&read(PLUGIN_MANIFEST))
                .ok()
                .and_then(|m| m.veka),
        };
        Ok(Self {
            id: package.id,
            kind: package.kind,
            name: package.name,
            description: package.description,
            author: package.author,
            license: package.license,
            category: package.category,
            versions: vec![Download {
                version: package.version,
                url: String::new(),
                sha256: String::new(),
                veka,
            }],
            folder: Some(dir.to_path_buf()),
            bundled: false,
        })
    }

    /// Checks that `archive`, downloaded from `download`, is the package the entry says.
    pub fn verify(&self, download: &Download, archive: &Path) -> Result<(), String> {
        let sha = file_sha256(archive)?;
        if sha != download.sha256 {
            return Err(format!(
                "the sha256 of the download is {sha}, not {}",
                download.sha256
            ));
        }
        let (package, _) = packages::inspect(archive)?;
        if package.id != self.id {
            return Err(format!("the archive holds `{}`, not `{}`", package.id, self.id));
        }
        if package.kind != self.kind {
            return Err(format!(
                "`{}` is a {}, not a {}",
                self.id,
                package.kind.name(),
                self.kind.name()
            ));
        }
        if package.version != download.version {
            return Err(format!(
                "the archive holds version {}, not {}",
                package.version, download.version
            ));
        }
        Ok(())
    }
}

/// `{ version: "1.0.0", url: "https://…", sha256: "…", veka: "^0.99" }`.
fn download(e: &Expr, errs: &mut Vec<Diagnostic>) -> Option<Download> {
    let ExprKind::Record(fields) = &e.kind else {
        errs.push(Diagnostic::error(
            e.span,
            "a version is `{ version, url, sha256 }`",
        ));
        return None;
    };
    let get = |name: &str, errs: &mut Vec<Diagnostic>| {
        let v = fields
            .iter()
            .find(|(k, _)| k == name)
            .and_then(|(_, v)| string(v));
        if v.is_none() {
            errs.push(Diagnostic::error(
                e.span,
                format!("`{name}` is missing, or not a text"),
            ));
        }
        v
    };
    let version = get("version", errs);
    let url = get("url", errs);
    let sha256 = get("sha256", errs);
    let version = version.and_then(|v| {
        Version::parse(&v).or_else(|| {
            errs.push(Diagnostic::error(e.span, "`version` is `major.minor.patch`"));
            None
        })
    });
    if url.as_deref().is_some_and(|u| !release_url(u)) {
        errs.push(Diagnostic::error(
            e.span,
            "`url` is a GitHub Release download: https://github.com/<owner>/<repo>/releases/download/<tag>/<file>",
        ));
    }
    if sha256
        .as_deref()
        .is_some_and(|s| s.len() != 64 || !s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
    {
        errs.push(Diagnostic::error(
            e.span,
            "`sha256` is 64 hexadecimal digits, lowercase (`sha256sum <file>`)",
        ));
    }
    let veka = fields.iter().find(|(k, _)| k == "veka").and_then(|(_, v)| {
        string(v).and_then(|s| VersionReq::parse(&s)).or_else(|| {
            errs.push(Diagnostic::error(
                v.span,
                "`veka` is a version request, like \"^0.99\"",
            ));
            None
        })
    });
    Some(Download {
        version: version?,
        url: url?,
        sha256: sha256?,
        veka,
    })
}

/// A file of a GitHub Release.
pub fn release_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://github.com/") else {
        return false;
    };
    let parts: Vec<&str> = rest.split('/').collect();
    matches!(parts.as_slice(), [_, _, "releases", "download", _, _])
        && parts.iter().all(|p| !p.is_empty() && *p != "." && *p != "..")
        && rest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.+~/".contains(&b))
}

/// Every package of the registry folder `dir`, sorted by id. All problems are returned together.
pub fn load(dir: &Path) -> Result<Vec<Entry>, String> {
    let mut entries = Vec::new();
    let mut problems = Vec::new();
    for author in children(dir)? {
        if author.is_file() {
            if author.extension().is_some_and(|e| e == "vk") {
                problems.push(format!("{}: entries go in <author>/<name>.vk", author.display()));
            }
            continue;
        }
        let official = author.file_name().is_some_and(|n| n == OFFICIAL_AUTHOR);
        for path in children(&author)? {
            let id = format!(
                "{}/{}",
                author.file_name().unwrap_or_default().to_string_lossy(),
                path.file_stem().unwrap_or_default().to_string_lossy()
            );
            let entry = if official {
                if !path.is_dir() {
                    Err("an official package is a folder, with its manifest".to_string())
                } else {
                    Entry::official(&id, &path)
                }
            } else if path.is_dir() {
                Err("only `veka/` packages are folders: list yours in <author>/<name>.vk".to_string())
            } else if path.extension().is_some_and(|e| e == "vk") {
                fs::read_to_string(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|text| {
                        Entry::parse(&id, &text).map_err(|errs| {
                            errs.iter()
                                .filter(|d| d.is_error())
                                .map(ToString::to_string)
                                .collect::<Vec<_>>()
                                .join("; ")
                        })
                    })
            } else {
                continue;
            };
            match entry {
                Ok(e) => entries.push(e),
                Err(e) => problems.push(format!("{id}: {e}")),
            }
        }
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    entries.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(entries)
}

fn children(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .collect();
    out.sort();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Write;

    use super::*;
    use crate::library::tests::tmp;

    const SHA: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn entry(url: &str) -> String {
        format!(
            r#"{{
                kind: "addon",
                name: "Fireworks",
                description: "Rockets.",
                author: "Ada",
                license: "MIT",
                versions: [
                    {{ version: "1.0.0", url: "{url}", sha256: "{SHA}" }},
                    {{ version: "1.2.0", url: "{url}", sha256: "{SHA}", veka: "^0.99" }},
                ],
            }}"#
        )
    }

    const URL: &str = "https://github.com/ada/fireworks/releases/download/v1/fireworks.vkaddon";

    fn errors(id: &str, source: &str) -> String {
        Entry::parse(id, source)
            .unwrap_err()
            .iter()
            .map(|d| d.message.clone())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn an_entry_lists_its_versions_newest_first() {
        let e = Entry::parse("ada/fireworks", &entry(URL)).unwrap();
        assert_eq!(e.id, "ada/fireworks");
        assert_eq!(e.kind, PackageKind::Addon);
        assert_eq!(e.name, "Fireworks");
        assert_eq!(e.versions[0].version, Version::new(1, 2, 0));
        assert_eq!(e.versions[0].veka, VersionReq::parse("^0.99"));
        assert_eq!(e.versions[1].url, URL);
        assert!(e.folder.is_none());
    }

    #[test]
    fn only_github_release_downloads_are_accepted() {
        for url in [
            "http://github.com/ada/fireworks/releases/download/v1/fireworks.vkaddon",
            "https://example.com/fireworks.vkaddon",
            "https://github.com.evil.com/ada/fireworks/releases/download/v1/f.vkaddon",
            "https://github.com/ada/fireworks/raw/main/fireworks.vkaddon",
            "https://github.com/ada/fireworks/releases/download/v1/../../x.vkaddon",
            "https://github.com/ada/fireworks/releases/download/v1/f.vkaddon?x=1",
        ] {
            assert!(errors("ada/fireworks", &entry(url)).contains("url"), "{url}");
        }
    }

    #[test]
    fn a_wrong_entry_says_why() {
        assert!(errors("Ada/Fireworks", &entry(URL)).contains("author/name"));
        assert!(errors("veka/fireworks", &entry(URL)).contains("official"));
        let text = entry(URL).replace(SHA, "ABC");
        assert!(errors("ada/fireworks", &text).contains("sha256"));
        let text = entry(URL).replace("1.2.0", "1.0.0");
        assert!(errors("ada/fireworks", &text).contains("twice"));
        let text = entry(URL).replace("\"addon\"", "\"theme\"");
        assert!(errors("ada/fireworks", &text).contains("kind"));
        let text = entry(URL).replace("license: \"MIT\",", "category: \"smells\",");
        assert!(errors("ada/fireworks", &text).contains("category"));
        let text = entry(URL).replace("name: \"Fireworks\",", "");
        assert!(errors("ada/fireworks", &text).contains("name"));
        let none = r#"{ kind: "addon", name: "A", versions: [] }"#;
        assert!(errors("ada/a", none).contains("versions"));
    }

    fn zip(path: &Path, files: &[(&str, &str)]) {
        let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
        for (name, text) in files {
            z.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(text.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }

    #[test]
    fn a_download_is_the_package_the_entry_says() {
        let d = tmp("registry-verify");
        let archive = d.join("fireworks.vkaddon");
        let manifest = r#"{ id: "ada/fireworks", name: "Fireworks", version: "1.2.0", entry: "a.vk" }"#;
        zip(&archive, &[("addon.vk", manifest), ("a.vk", "view A {}")]);
        let sha = crate::library::file_sha256(&archive).unwrap();
        let mut e = Entry::parse("ada/fireworks", &entry(URL)).unwrap();
        let mut download = e.versions[0].clone();

        let err = e.verify(&download, &archive).unwrap_err();
        assert!(err.contains("sha256"), "{err}");

        download.sha256 = sha;
        e.verify(&download, &archive).unwrap();

        download.version = Version::new(1, 0, 0);
        let err = e.verify(&download, &archive).unwrap_err();
        assert!(err.contains("1.2.0"), "{err}");

        download.version = Version::new(1, 2, 0);
        e.id = "ada/other".into();
        let err = e.verify(&download, &archive).unwrap_err();
        assert!(err.contains("ada/fireworks"), "{err}");
    }

    #[test]
    fn the_registry_holds_links_and_official_folders() {
        let d = tmp("registry-load");
        fs::create_dir_all(d.join("ada")).unwrap();
        fs::write(d.join("ada/fireworks.vk"), entry(URL)).unwrap();
        fs::create_dir_all(d.join("veka/clock")).unwrap();
        fs::write(
            d.join("veka/clock/addon.vk"),
            r#"{ id: "veka/clock", name: "Clock", version: "1.0.0", entry: "a.vk", author: "Veka" }"#,
        )
        .unwrap();
        fs::write(d.join("veka/clock/a.vk"), "view A {}").unwrap();
        fs::write(d.join("README.md"), "how to publish").unwrap();

        let all = load(&d).unwrap();
        let ids: Vec<&str> = all.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["ada/fireworks", "veka/clock"]);
        let clock = &all[1];
        assert_eq!(clock.name, "Clock");
        assert_eq!(clock.versions[0].version, Version::new(1, 0, 0));
        assert_eq!(clock.folder.as_deref(), Some(d.join("veka/clock").as_path()));

        // A folder whose manifest has another id, and a third party publishing a folder.
        fs::write(
            d.join("veka/clock/addon.vk"),
            r#"{ id: "veka/watch", name: "Clock", version: "1.0.0", entry: "a.vk" }"#,
        )
        .unwrap();
        fs::create_dir_all(d.join("ada/folder")).unwrap();
        let err = load(&d).unwrap_err();
        assert!(err.contains("veka/watch"), "{err}");
        assert!(err.contains("ada/folder"), "{err}");
    }
}
