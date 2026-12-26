//! An add-on: Veka elements written in `.vk` (views, timelines, themes, resources), never native code.
//!
//! ```text
//! fireworks/
//! ├─ addon.vk      ← manifest
//! ├─ Sources/
//! │  └─ Fireworks.vk
//! ├─ Resources/
//! ├─ Preview.png
//! └─ README.md
//! ```
//!
//! ```text
//! // addon.vk
//! {
//!     id: "theminiboss/fireworks",
//!     name: "Fireworks Button",
//!     version: "1.2.0",
//!     veka: "^0.1",
//!     description: "A button that launches fireworks.",
//!     author: "TheMiniBoss",
//!     license: "MIT",
//!     category: "effects",
//!     entry: "Sources/Fireworks.vk",
//!     platforms: ["windows", "macos", "web"],
//!     permissions: ["files"],
//!     plugins: [],
//!     addons: [{ id: "theminiboss/particles", version: "^1.0" }],
//! }
//! ```

use veka_lang::ast::{Expr, ExprKind};
use veka_lang::{Diagnostic, parse_expr};

use crate::category::Category;
use crate::manifest::{Platform, string};
use crate::semver::{Version, VersionReq};

/// The manifest file of an add-on, at the root of its folder.
pub const ADDON_MANIFEST: &str = "addon.vk";

/// A package another one needs: `{ id: "veka/sfml", version: "^1.0" }`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dependency {
    pub id: String,
    pub version: VersionReq,
}

/// What an add-on may do through the system functions, declared in its manifest and accepted by the
/// user when it is activated.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Permission {
    /// Read and write files, list folders (`readFile`, `writeFile`, `listDir`…).
    Files,
    /// Open the system's file dialogs.
    Dialogs,
    /// Reach the network (no function needs it yet).
    Network,
    /// Open and create Veka projects.
    Projects,
}

impl Permission {
    pub const ALL: [Permission; 4] = [
        Permission::Files,
        Permission::Dialogs,
        Permission::Network,
        Permission::Projects,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Permission::Files => "files",
            Permission::Dialogs => "dialogs",
            Permission::Network => "network",
            Permission::Projects => "projects",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.name() == s)
    }

    /// The permission a system function needs, `None` for a function any add-on may call.
    pub fn of_function(name: &str) -> Option<Self> {
        Some(match name {
            "readFile" | "writeFile" | "listDir" | "createDir" | "removePath" | "renamePath"
            | "fileExists" | "isDirectory" | "fileSize" | "fileTree" | "loadImage" | "launchFiles" => {
                Permission::Files
            }
            "openFileDialog" | "saveFileDialog" | "chooseFolderDialog" => Permission::Dialogs,
            "openProject" | "createProject" | "libraryPackages" | "packageInfo" | "installPackage"
            | "uninstallPackage" | "setPackageActive" | "openLibrary" | "openHub" | "restartEditor"
            | "exportPlan" | "exportApp" => Permission::Projects,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AddonManifest {
    /// `author/name`: lowercase letters, digits, `-` and `_`.
    pub id: String,
    pub name: String,
    pub version: Version,
    /// The versions of Veka it works with (`None`: any).
    pub veka: Option<VersionReq>,
    pub description: String,
    pub author: String,
    pub license: String,
    /// Where the Library lists it.
    pub category: Category,
    /// What `import "@id"` gives, relative to the add-on's folder.
    pub entry: String,
    pub platforms: Vec<Platform>,
    pub permissions: Vec<Permission>,
    /// Plugins it needs (the native code an add-on never contains).
    pub plugins: Vec<Dependency>,
    /// Other add-ons it needs.
    pub addons: Vec<Dependency>,
}

/// `author/name`, each part of lowercase letters, digits, `-` and `_`.
pub fn valid_id(id: &str) -> bool {
    let part = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    };
    matches!(id.split_once('/'), Some((a, n)) if part(a) && part(n))
}

impl AddonManifest {
    /// Reads an `addon.vk`; every error is returned, with its position.
    pub fn parse(source: &str) -> Result<Self, Vec<Diagnostic>> {
        let expr = parse_expr(source).map_err(|e| vec![e])?;
        let ExprKind::Record(fields) = &expr.kind else {
            return Err(vec![Diagnostic::error(
                expr.span,
                "an add-on manifest is a record: `{ id: \"author/name\", … }`",
            )]);
        };
        let mut errs = Vec::new();
        let get = |name: &str| fields.iter().find(|(k, _)| k == name).map(|(_, v)| v);
        let text = |name: &str, required: bool, errs: &mut Vec<Diagnostic>| -> Option<String> {
            match get(name) {
                None if required => {
                    errs.push(Diagnostic::error(expr.span, format!("field `{name}` is missing")));
                    None
                }
                None => Some(String::new()),
                Some(e) => string(e).or_else(|| {
                    errs.push(Diagnostic::error(e.span, format!("`{name}` must be a text")));
                    None
                }),
            }
        };
        let id = text("id", true, &mut errs);
        if let (Some(id), Some(e)) = (&id, get("id"))
            && !valid_id(id)
        {
            errs.push(Diagnostic::error(
                e.span,
                "`id` is `author/name`, in lowercase letters, digits, `-` and `_`",
            ));
        }
        let name = text("name", true, &mut errs);
        let version = text("version", true, &mut errs).and_then(|v| {
            Version::parse(&v).or_else(|| {
                errs.push(Diagnostic::error(
                    get("version").map_or(expr.span, |e| e.span),
                    "`version` is `major.minor.patch`, like \"1.2.0\"",
                ));
                None
            })
        });
        let veka = match get("veka") {
            None => None,
            Some(e) => match string(e).and_then(|s| VersionReq::parse(&s)) {
                Some(r) => Some(r),
                None => {
                    errs.push(Diagnostic::error(
                        e.span,
                        "`veka` is a version request, like \"^0.1\"",
                    ));
                    None
                }
            },
        };
        let description = text("description", false, &mut errs);
        let author = text("author", false, &mut errs);
        let license = text("license", false, &mut errs);
        let entry = text("entry", true, &mut errs);
        if let (Some(entry), Some(e)) = (&entry, get("entry"))
            && !inside(entry)
        {
            errs.push(Diagnostic::error(
                e.span,
                "`entry` must stay inside the add-on's folder",
            ));
        }
        let platforms = match get("platforms") {
            None => Platform::ALL.to_vec(),
            Some(e) => names(
                e,
                "platforms",
                Platform::from_name,
                "windows, macos or web",
                &mut errs,
            ),
        };
        let permissions = match get("permissions") {
            None => Vec::new(),
            Some(e) => names(
                e,
                "permissions",
                Permission::from_name,
                "files, dialogs, network or projects",
                &mut errs,
            ),
        };
        let plugins = get("plugins").map_or_else(Vec::new, |e| dependencies(e, "plugins", &mut errs));
        let addons = get("addons").map_or_else(Vec::new, |e| dependencies(e, "addons", &mut errs));
        let category = Category::read(get("category"), &mut errs);
        for (k, v) in fields {
            const KNOWN: [&str; 13] = [
                "id",
                "name",
                "version",
                "veka",
                "description",
                "author",
                "license",
                "category",
                "entry",
                "platforms",
                "permissions",
                "plugins",
                "addons",
            ];
            if !KNOWN.contains(&k.as_str()) {
                errs.push(Diagnostic::warning(v.span, format!("unknown field `{k}`")));
            }
        }
        if errs.iter().any(Diagnostic::is_error) {
            return Err(errs);
        }
        let id = id.unwrap();
        Ok(Self {
            category: Category::of(&id, category),
            id,
            name: name.unwrap(),
            version: version.unwrap(),
            veka,
            description: description.unwrap(),
            author: author.unwrap(),
            license: license.unwrap(),
            entry: entry.unwrap(),
            platforms,
            permissions,
            plugins,
            addons,
        })
    }
}

/// A relative path written with `/` that does not leave its folder.
pub(crate) fn inside(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && !path.contains(':')
        && path.split('/').all(|s| s != "..")
}

/// An array of names, each turned into a value by `known`.
fn names<T: PartialEq>(
    e: &Expr,
    field: &str,
    known: impl Fn(&str) -> Option<T>,
    expected: &str,
    errs: &mut Vec<Diagnostic>,
) -> Vec<T> {
    let ExprKind::Array(items) = &e.kind else {
        errs.push(Diagnostic::error(
            e.span,
            format!("`{field}` is an array of texts"),
        ));
        return Vec::new();
    };
    let mut out = Vec::new();
    for it in items {
        match string(it).and_then(|s| known(&s)) {
            Some(v) if !out.contains(&v) => out.push(v),
            Some(_) => {}
            None => errs.push(Diagnostic::error(
                it.span,
                format!("unknown in `{field}` ({expected})"),
            )),
        }
    }
    out
}

/// `[{ id: "author/name", version: "^1.0" }, …]`.
pub(crate) fn dependencies(e: &Expr, field: &str, errs: &mut Vec<Diagnostic>) -> Vec<Dependency> {
    let ExprKind::Array(items) = &e.kind else {
        errs.push(Diagnostic::error(
            e.span,
            format!("`{field}` is an array: `[{{ id: \"author/name\", version: \"^1.0\" }}]`"),
        ));
        return Vec::new();
    };
    let mut out: Vec<Dependency> = Vec::new();
    for it in items {
        let ExprKind::Record(f) = &it.kind else {
            errs.push(Diagnostic::error(
                it.span,
                "a dependency is `{ id: \"author/name\", version: \"^1.0\" }`",
            ));
            continue;
        };
        let get = |n: &str| f.iter().find(|(k, _)| k == n).and_then(|(_, v)| string(v));
        let Some(id) = get("id").filter(|id| valid_id(id)) else {
            errs.push(Diagnostic::error(it.span, "`id` is `author/name`, in lowercase"));
            continue;
        };
        let Some(version) = VersionReq::parse(&get("version").unwrap_or_else(|| "0".into())) else {
            errs.push(Diagnostic::error(
                it.span,
                "`version` is a request: \"^1.2\" (compatible) or \"=1.2.0\" (exact)",
            ));
            continue;
        };
        let id = match field {
            "plugins" => crate::renamed::current_id(&id).to_string(),
            _ => id,
        };
        if out.iter().any(|d| d.id == id) {
            errs.push(Diagnostic::error(it.span, format!("`{id}` is listed twice")));
            continue;
        }
        out.push(Dependency { id, version });
    }
    out
}

/// `[{ id: "…", version: "…" }, …]` as `.vk` text.
pub(crate) fn dependencies_source(list: &[Dependency]) -> String {
    let items: Vec<String> = list
        .iter()
        .map(|d| format!("{{ id: \"{}\", version: \"{}\" }}", d.id, d.version))
        .collect();
    format!("[{}]", items.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIREWORKS: &str = r#"{
        id: "theminiboss/fireworks",
        name: "Fireworks Button",
        version: "1.2.0",
        veka: "^0.1",
        entry: "Sources/Fireworks.vk",
        permissions: ["files"],
        addons: [{ id: "theminiboss/particles", version: "^1.0" }],
    }"#;

    #[test]
    fn parse_a_manifest() {
        let m = AddonManifest::parse(FIREWORKS).unwrap();
        assert_eq!(m.id, "theminiboss/fireworks");
        assert_eq!(m.version, Version::new(1, 2, 0));
        assert_eq!(m.platforms, Platform::ALL);
        assert_eq!(m.permissions, [Permission::Files]);
        assert_eq!(m.addons[0].id, "theminiboss/particles");
        assert!(m.addons[0].version.matches(Version::new(1, 4, 0)));
        assert_eq!(m.description, "");
    }

    #[test]
    fn manifest_errors() {
        let errs = AddonManifest::parse(
            r#"{ id: "Fireworks", name: 1, version: "one", entry: "../x.vk", permissions: ["root"] }"#,
        )
        .unwrap_err();
        let all: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
        assert_eq!(errs.len(), 5, "{all:?}");
        assert!(AddonManifest::parse("[]").is_err());
    }

    #[test]
    fn ids_and_paths() {
        assert!(valid_id("veka/sfml") && valid_id("a-b/c_9"));
        assert!(!valid_id("veka") && !valid_id("Veka/sfml") && !valid_id("a/b/c") && !valid_id("/b"));
        assert!(inside("Sources/A.vk") && !inside("../A.vk") && !inside("/A.vk") && !inside("C:/A.vk"));
    }

    #[test]
    fn functions_and_permissions() {
        assert_eq!(Permission::of_function("readFile"), Some(Permission::Files));
        assert_eq!(
            Permission::of_function("openFileDialog"),
            Some(Permission::Dialogs)
        );
        assert_eq!(Permission::of_function("formatDate"), None);
    }
}
