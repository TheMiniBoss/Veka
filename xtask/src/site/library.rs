//! The Library on the website, from `registry/`: a card and a page per package, the archives of the official
//! ones, and `library.json`, the catalogue Veka reads.

use std::collections::BTreeMap;
use std::path::Path;

use veka_project::Category;
use veka_project::packages::PackageKind;

use super::{Language, Source, esc, rel_url, write};
use crate::registry::Package;

/// The pages of the packages: `library/<author>/<name>`, the same in every language.
pub fn sources(packages: &[Package]) -> Vec<Source> {
    packages
        .iter()
        .map(|p| Source {
            reference: format!("library/{}", p.entry.id),
            file: match p.entry.folder {
                _ if p.entry.bundled => format!(
                    "plugins/{}/README.md",
                    p.entry.id.split('/').next_back().unwrap_or_default()
                ),
                Some(_) => format!("registry/{}/addon.vk", p.entry.id),
                None => format!("registry/{}.vk", p.entry.id),
            },
            meta: BTreeMap::from([
                ("title".to_string(), p.entry.name.clone()),
                ("summary".to_string(), p.entry.description.clone()),
                ("layout".to_string(), "package".to_string()),
                ("package".to_string(), p.entry.id.clone()),
            ]),
            body: String::new(),
        })
        .collect()
}

fn kind(lang: &Language, k: PackageKind) -> String {
    lang.t(match k {
        PackageKind::Addon => "library.addon",
        PackageKind::Plugin => "library.plugin",
    })
}

/// The name of a category in `lang`.
fn category(lang: &Language, c: Category) -> String {
    lang.t(&format!("library.category.{}", c.id()))
}

/// The cards of every package, by category, on the Library's page (`from`).
pub fn cards(lang: &Language, from: &str, packages: &[Package]) -> String {
    if packages.is_empty() {
        return format!("<p class=\"muted\">{}</p>", esc(&lang.t("library.empty")));
    }
    let mut html = String::new();
    for c in Category::ALL {
        let of_category: Vec<&Package> = packages.iter().filter(|p| p.entry.category == c).collect();
        if !of_category.is_empty() {
            html.push_str(&format!("<h2>{}</h2>", esc(&category(lang, c))));
            html.push_str(&grid(lang, from, &of_category));
        }
    }
    html
}

fn grid(lang: &Language, from: &str, packages: &[&Package]) -> String {
    let mut html = String::from("<div class=\"cards\">");
    for p in packages {
        let out = lang
            .page(&format!("library/{}", p.entry.id))
            .map(|page| rel_url(from, &page.out))
            .unwrap_or_default();
        html.push_str(&format!(
            "<a class=\"card panel\" href=\"{}\"><h3>{}</h3><p>{}</p><p class=\"package-meta\"><span class=\"badge\">{}</span> {}{}</p></a>",
            esc(&out),
            esc(&p.entry.name),
            esc(&p.entry.description),
            esc(&kind(lang, p.entry.kind)),
            esc(&p.entry.author),
            if p.entry.bundled {
                format!(" · {}", esc(&lang.t("library.bundled")))
            } else {
                String::new()
            },
        ));
    }
    html.push_str("</div>");
    html
}

/// What a package's page (`from`) shows: install, download and facts.
pub fn details(lang: &Language, from: &str, package: &Package) -> String {
    let e = &package.entry;
    let Some(latest) = e.versions.first() else {
        return String::new();
    };
    let downloads = lang
        .page("downloads/index")
        .map(|p| rel_url(from, &p.out))
        .unwrap_or_default();
    let mut html = if e.bundled {
        format!(
            "<p><span class=\"badge\">{}</span> {}</p>\n\
             <p class=\"muted\">{} <a href=\"{}\">{}</a></p>\n",
            esc(&lang.t("library.bundled")),
            esc(&lang.t("library.activate")),
            esc(&lang.t("library.noveka")),
            esc(&downloads),
            esc(&lang.t("library.get")),
        )
    } else {
        format!(
            "<div class=\"package-actions\"><a class=\"btn primary\" href=\"veka://library/{}\">{}</a> <a class=\"btn\" href=\"{}\">{}</a></div>\n\
         <p class=\"muted\">{} <a href=\"{}\">{}</a></p>\n",
            esc(&e.id),
            esc(&lang.t(match e.kind {
                PackageKind::Addon => "library.add",
                PackageKind::Plugin => "library.install",
            })),
            esc(&latest.url),
            esc(&lang.t("library.download")),
            esc(&lang.t("library.noveka")),
            esc(&downloads),
            esc(&lang.t("library.get")),
        )
    };
    if e.bundled {
        // Nothing to install, nothing to warn about.
    } else if e.kind == PackageKind::Plugin {
        html.push_str(&format!(
            "<aside class=\"callout warning\"><p>{}</p></aside>\n",
            esc(&lang.t("library.native"))
        ));
    } else {
        html.push_str(&format!(
            "<p>{}</p>\n<p><code>import \"@{}\"</code></p>\n",
            esc(&lang.t("library.use")),
            esc(&e.id)
        ));
    }
    let mut facts = vec![
        ("library.kind", kind(lang, e.kind)),
        ("library.category", category(lang, e.category)),
        ("library.version", latest.version.to_string()),
        ("library.author", e.author.clone()),
        ("library.license", e.license.clone()),
    ];
    if let Some(veka) = latest.veka {
        facts.push(("library.requires", veka.to_string()));
    }
    html.push_str("<dl class=\"package-facts\">");
    for (label, value) in facts {
        if !value.is_empty() {
            html.push_str(&format!(
                "<dt>{}</dt><dd>{}</dd>",
                esc(&lang.t(label)),
                esc(&value)
            ));
        }
    }
    if !e.bundled {
        html.push_str(&format!(
            "<dt>SHA-256</dt><dd><code>{}</code></dd>",
            esc(&latest.sha256)
        ));
    }
    html.push_str("</dl>\n");
    if e.versions.len() > 1 {
        html.push_str(&format!("<h2>{}</h2>\n<ul>", esc(&lang.t("library.older"))));
        for v in &e.versions[1..] {
            html.push_str(&format!("<li><a href=\"{}\">{}</a></li>", esc(&v.url), v.version));
        }
        html.push_str("</ul>\n");
    }
    html
}

/// The catalogue Veka reads.
pub fn index(packages: &[Package]) -> String {
    let list: Vec<serde_json::Value> = packages
        .iter()
        .map(|p| {
            let e = &p.entry;
            serde_json::json!({
                "id": e.id,
                "kind": e.kind.name(),
                "name": e.name,
                "description": e.description,
                "author": e.author,
                "license": e.license,
                "category": e.category.id(),
                "bundled": e.bundled,
                "versions": e.versions.iter().map(|v| serde_json::json!({
                    "version": v.version.to_string(),
                    "url": v.url,
                    "sha256": v.sha256,
                    "veka": v.veka.map(|r| r.to_string()),
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    format!("{}\n", serde_json::json!({ "packages": list }))
}

/// Writes `library.json` and the official archives.
pub fn publish(out: &Path, packages: &[Package]) -> Result<(), String> {
    write(&out.join("library.json"), &index(packages))?;
    for (name, bytes) in packages.iter().filter_map(|p| p.archive.as_ref()) {
        let path = out.join("library/files").join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use veka_project::registry::Entry;

    use super::*;

    fn package(kind: &str) -> Package {
        let source = format!(
            r#"{{
                kind: "{kind}",
                name: "<b>Sparks</b>",
                description: "A & B",
                author: "Ada",
                versions: [
                    {{ version: "1.0.0", url: "https://github.com/ada/s/releases/download/v1/s.zip", sha256: "{}" }},
                    {{ version: "1.1.0", url: "https://github.com/ada/s/releases/download/v2/s.zip", sha256: "{}", veka: "^0.99" }},
                ],
            }}"#,
            "a".repeat(64),
            "b".repeat(64)
        );
        Package {
            entry: Entry::parse("ada/sparks", &source).unwrap(),
            archive: None,
        }
    }

    fn lang() -> Language {
        Language {
            code: "en".into(),
            strings: super::super::read_strings(&crate::root().join("site/i18n/en.txt")).unwrap(),
            pages: Vec::new(),
        }
    }

    #[test]
    fn a_package_page_escapes_its_texts_and_installs_through_veka() {
        let lang = lang();
        let html = details(&lang, "en/library/ada/sparks.html", &package("plugin"));
        assert!(html.contains("href=\"veka://library/ada/sparks\""), "{html}");
        assert!(html.contains("native code"), "a plugin warns: {html}");
        assert!(html.contains(&"b".repeat(64)), "the newest version: {html}");
        let cards = cards(&lang, "en/library/index.html", &[package("addon")]);
        assert!(cards.contains("&lt;b&gt;Sparks&lt;/b&gt;"), "{cards}");
        assert!(cards.contains("<h2>Other</h2>"), "{cards}");
        assert!(!details(&lang, "a.html", &package("addon")).contains("native code"));
    }

    #[test]
    fn the_catalogue_lists_every_version() {
        let json: serde_json::Value = serde_json::from_str(&index(&[package("addon")])).unwrap();
        let p = &json["packages"][0];
        assert_eq!(p["id"], "ada/sparks");
        assert_eq!(p["kind"], "addon");
        assert_eq!(p["category"], "other");
        assert_eq!(p["versions"][0]["version"], "1.1.0");
        assert_eq!(p["versions"][0]["veka"], "^0.99.0");
        assert_eq!(p["versions"][1]["veka"], serde_json::Value::Null);
    }

    #[test]
    fn the_plugins_that_ship_with_veka_are_listed_with_nothing_to_install() {
        let packages = crate::registry::bundled(&crate::root()).unwrap();
        let ids: Vec<&str> = packages.iter().map(|p| p.entry.id.as_str()).collect();
        assert_eq!(ids, ["veka/dock", "veka/glass", "veka/lyoka"]);
        let json: serde_json::Value = serde_json::from_str(&index(&packages)).unwrap();
        assert_eq!(json["packages"][0]["category"], "layout");
        assert_eq!(json["packages"][1]["category"], "effects");
        assert_eq!(json["packages"][2]["category"], "3d");
        assert_eq!(json["packages"][2]["bundled"], true);
        let html = details(&lang(), "en/library/veka/lyoka.html", &packages[2]);
        assert!(html.contains("Comes with Veka"), "{html}");
        assert!(
            !html.contains("veka://library") && !html.contains("SHA-256"),
            "{html}"
        );
    }
}
