//! The rules of the Veka Guidelines on the website's Design pages.
//!
//! A page lists the rules of guideline pages with `guidelines: presentations, settings` in its front matter;
//! `<!-- rules: all -->` in a page becomes the index of every rule. Ids and levels come from `Docs/guidelines/`;
//! the statements in the page's language come from `site/i18n/<lang>-rules.txt`, which must cover every rule.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use super::{BASE_URL, Strings};

/// A guideline page and its rules (id, required).
pub struct Guidelines {
    pages: Vec<(String, Vec<(String, bool)>)>,
}

impl Guidelines {
    pub fn load(root: &Path) -> Result<Self, String> {
        let dir = root.join("Docs/guidelines");
        let overview = fs::read_to_string(dir.join("README.md"))
            .map_err(|e| format!("Docs/guidelines/README.md: {e}"))?;
        let mut pages = Vec::new();
        for entry in fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let path = entry.map_err(|e| e.to_string())?.path();
            let slug = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            if path.extension().is_none_or(|e| e != "md") || slug == "README" {
                continue;
            }
            let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let rules = text
                .lines()
                .filter_map(|l| l.strip_prefix("### VG-"))
                .filter_map(|l| {
                    let (id, rest) = l.split_once(' ')?;
                    Some((format!("VG-{id}"), rest.starts_with("(must)")))
                })
                .collect();
            pages.push((slug, rules));
        }
        // In the order of the overview's links.
        let rank = |s: &str| overview.find(&format!("({s}.md)")).unwrap_or(usize::MAX);
        pages.sort_by(|a, b| rank(&a.0).cmp(&rank(&b.0)).then(a.0.cmp(&b.0)));
        Ok(Self { pages })
    }

    /// The translations of `lang`, checked against the guidelines; `None` when the language has none.
    pub fn translations(&self, root: &Path, lang: &str) -> Result<Option<HashMap<String, String>>, String> {
        let path = root.join("site/i18n").join(format!("{lang}-rules.txt"));
        if !path.exists() {
            return Ok(None);
        }
        let strings = super::read_strings(&path)?;
        let mut expected: Vec<String> = Vec::new();
        for (slug, rules) in &self.pages {
            expected.push(format!("page.{slug}"));
            expected.extend(rules.iter().map(|r| r.0.clone()));
        }
        let missing: Vec<&str> = expected
            .iter()
            .filter(|k| !strings.contains_key(*k))
            .map(String::as_str)
            .collect();
        let mut extra: Vec<&str> = strings
            .keys()
            .filter(|k| !expected.contains(k))
            .map(String::as_str)
            .collect();
        extra.sort();
        if !missing.is_empty() || !extra.is_empty() {
            return Err(format!(
                "{}: translate {missing:?} (new in Docs/guidelines), remove {extra:?} (no longer there)",
                path.display()
            ));
        }
        Ok(Some(strings))
    }

    /// The Markdown of the rules of `slugs`, or of every page with a heading each when `all`.
    fn list(
        &self,
        slugs: &[&str],
        all: bool,
        tr: &HashMap<String, String>,
        ui: &Strings,
    ) -> Result<String, String> {
        let label = |k: &str| ui.get(k).cloned().unwrap_or_else(|| k.to_string());
        let mut out = String::new();
        for slug in slugs {
            let Some((_, rules)) = self.pages.iter().find(|p| p.0 == *slug) else {
                return Err(format!("`guidelines: {slug}`: no Docs/guidelines/{slug}.md"));
            };
            if all {
                out.push_str(&format!("## {}\n\n", tr[&format!("page.{slug}")]));
            } else if slugs.len() > 1 {
                out.push_str(&format!("### {}\n\n", tr[&format!("page.{slug}")]));
            }
            for (id, must) in rules {
                let level = label(if *must { "rules.must" } else { "rules.should" });
                out.push_str(&format!("- **{id}** · *{level}* · {}\n", tr[id]));
            }
            out.push_str(&format!(
                "\n{} [{slug}.md]({BASE_URL}guidelines/{slug}.md)\n\n",
                label("rules.source")
            ));
        }
        Ok(out)
    }

    /// `body` with its rules: the section of `guidelines:` at the end, and the index at the marker.
    pub fn expand(
        &self,
        body: &str,
        meta: Option<&str>,
        tr: Option<&HashMap<String, String>>,
        ui: &Strings,
        file: &str,
    ) -> Result<String, String> {
        let marker = "<!-- rules: all -->";
        if meta.is_none() && !body.contains(marker) {
            return Ok(body.to_string());
        }
        let tr = tr.ok_or_else(|| format!("{file}: rules need site/i18n/<lang>-rules.txt"))?;
        let mut out = body.to_string();
        if out.contains(marker) {
            let slugs: Vec<&str> = self.pages.iter().map(|p| p.0.as_str()).collect();
            out = out.replace(marker, &self.list(&slugs, true, tr, ui)?);
        }
        if let Some(meta) = meta {
            let slugs: Vec<&str> = meta.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
            let title = ui.get("rules.title").map_or("Rules", String::as_str);
            out = format!(
                "{}\n\n## {title}\n\n{}",
                out.trim_end(),
                self.list(&slugs, false, tr, ui)
                    .map_err(|e| format!("{file}: {e}"))?
            );
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn french_rules_cover_the_guidelines() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let g = Guidelines::load(root).unwrap();
        let tr = g.translations(root, "fr").unwrap().expect("fr-rules.txt");
        let ui: Strings = [("rules.title", "Règles"), ("rules.must", "obligatoire")]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let out = g
            .expand("Intro", Some("presentations"), Some(&tr), &ui, "x.md")
            .unwrap();
        assert!(out.starts_with("Intro\n\n## Règles\n\n"));
        assert!(
            out.contains("- **VG-BUTTON-03** · *obligatoire* · Annuler à gauche"),
            "{out}"
        );
        assert!(g.expand("a", Some("nope"), Some(&tr), &ui, "x.md").is_err());
        let all = g
            .expand("<!-- rules: all -->", None, Some(&tr), &ui, "x.md")
            .unwrap();
        assert_eq!(all.matches("\n## ").count() + 1, g.pages.len());
        assert_eq!(g.expand("plain", None, None, &ui, "x.md").unwrap(), "plain");
    }
}
