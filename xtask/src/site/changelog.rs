//! `changelog.json`: the changes of each released version, read from `Docs/CHANGELOG.md`, for the Downloads page.
//!
//! An entry titled `## X.Y.Z: …` starts a version. Entries without a version below it (docs, website, CI…) were
//! released with it, so they join it; entries above the newest version are not released yet and are left out.
//! Inside an entry, `### Added`, `### Changed`, `### Removed` and `### Known issues` sort the points. Points
//! before any of these headings (older entries) are kept with no category.

use pulldown_cmark::{Options, Parser, html};

use super::json_string;

/// The categories, as written in the CHANGELOG, and their key in the JSON.
const KINDS: &[(&str, &str)] = &[
    ("Added", "added"),
    ("Changed", "changed"),
    ("Removed", "removed"),
    ("Known issues", "issues"),
];

struct Version {
    number: String,
    /// The entry's title, after the version (`The installer opens on older Intel graphics`).
    title: String,
    /// Markdown of each category, by its key (`""` for points with no category).
    sections: Vec<(&'static str, String)>,
}

fn version_of(heading: &str) -> Option<&str> {
    let (number, _) = heading.split_once(':')?;
    let parts: Vec<&str> = number.split('.').collect();
    (parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())))
    .then_some(number)
}

fn parse(text: &str) -> Vec<Version> {
    let mut versions: Vec<Version> = Vec::new();
    let mut kind: &'static str = "";
    for line in text.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            kind = "";
            if let Some(number) = version_of(heading.trim()) {
                versions.push(Version {
                    number: number.to_string(),
                    title: heading.trim()[number.len() + 1..].trim().to_string(),
                    sections: Vec::new(),
                });
            }
            continue;
        }
        let Some(version) = versions.last_mut() else {
            continue;
        };
        if let Some(heading) = line.strip_prefix("### ") {
            // Older entries have their own subheadings: their points have no category.
            kind = KINDS
                .iter()
                .find(|(title, _)| *title == heading.trim())
                .map_or("", |(_, key)| *key);
            continue;
        }
        let section = match version.sections.iter_mut().find(|(key, _)| *key == kind) {
            Some((_, section)) => section,
            None => {
                version.sections.push((kind, String::new()));
                &mut version.sections.last_mut().unwrap().1
            }
        };
        // Two entries in a row stay one list.
        if !(line.trim().is_empty() && section.is_empty()) {
            section.push_str(line);
            section.push('\n');
        }
    }
    for version in &mut versions {
        version
            .sections
            .retain(|(_, markdown)| !markdown.trim().is_empty());
        version
            .sections
            .sort_by_key(|(key, _)| KINDS.iter().position(|(_, k)| k == key).unwrap_or(KINDS.len()));
    }
    versions
}

fn to_html(markdown: &str) -> String {
    // Points written as several lists (one per entry) become one list.
    let joined: String = markdown
        .lines()
        .filter(|l| !l.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    let mut out = String::new();
    html::push_html(&mut out, Parser::new_ext(&joined, Options::ENABLE_STRIKETHROUGH));
    out.trim().to_string()
}

/// `[{"version":"0.62.1","title":"…","sections":[{"kind":"added","html":"<ul>…</ul>"}]}]`, newest first.
pub fn build(text: &str) -> String {
    let versions = parse(text)
        .into_iter()
        .map(|version| {
            let sections = version
                .sections
                .iter()
                .map(|(kind, markdown)| {
                    format!(
                        "{{\"kind\":{},\"html\":{}}}",
                        json_string(kind),
                        json_string(&to_html(markdown))
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            format!(
                "{{\"version\":{},\"title\":{},\"sections\":[{sections}]}}",
                json_string(&version.number),
                json_string(&version.title)
            )
        })
        .collect::<Vec<_>>();
    format!("[{}]\n", versions.join(",\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "# Changelog\n\n## Not released\n- Soon.\n\n## 0.2.0: Big step\n### Added\n- A `thing`,\n  on two lines.\n### Known issues\n- A bug.\n\n## Website\n### Added\n- A page.\n### Removed\n- Old page.\n\n## 0.1.0: First\n- Plain point.\n";

    #[test]
    fn versions_and_categories() {
        let versions = parse(SAMPLE);
        assert_eq!(versions.len(), 2);
        assert_eq!(versions[0].number, "0.2.0");
        assert_eq!(versions[0].title, "Big step");
        let kinds: Vec<&str> = versions[0].sections.iter().map(|(k, _)| *k).collect();
        assert_eq!(kinds, ["added", "removed", "issues"]);
        let added = to_html(&versions[0].sections[0].1);
        assert_eq!(added.matches("<li>").count(), 2, "{added}");
        assert!(added.contains("<code>thing</code>"));
        assert_eq!(versions[1].sections[0].0, "");
    }

    #[test]
    fn other_subheadings_have_no_category() {
        let versions = parse("## 0.1.0: A\n### Images\n- x\n");
        assert_eq!(versions[0].sections[0].0, "");
    }

    #[test]
    fn version_titles() {
        assert_eq!(version_of("0.62.1: Title"), Some("0.62.1"));
        assert_eq!(version_of("CI: macOS jobs"), None);
        assert_eq!(version_of("Website: a page"), None);
    }
}
